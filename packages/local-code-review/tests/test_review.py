"""Exercise local review evidence in real Git indexes, including partial staging."""

from pathlib import Path
import unittest
import subprocess
import sys
import tempfile
import json
import os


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

    def test_the_same_index_gives_the_same_candidate(self):
        (self.repo / "file").write_text("staged")
        self.git("add", "file")
        first = self.review("candidate")
        # Another identity and a later clock must not change the candidate's id.
        self.git("config", "user.name", "Someone else")
        self.git("config", "commit.gpgsign", "false")
        later = subprocess.run([sys.executable, HELPER, "candidate"], cwd=self.repo, capture_output=True,
                               text=True, check=True, env={**os.environ, "GIT_COMMITTER_DATE": "2030-01-01T00:00:00Z"})
        self.assertEqual(later.stdout.strip(), first)
        self.git("commit", "-qm", "Initial")
        (self.repo / "file").write_text("changed")
        self.git("add", "file")
        self.assertEqual(self.review("candidate"), self.review("candidate"))
        self.assertNotEqual(self.review("candidate"), first)

    def test_a_change_unrelated_to_the_branch_gets_a_note(self):
        def note():
            return subprocess.run([sys.executable, HELPER, "candidate"], cwd=self.repo,
                                  capture_output=True, text=True, check=True).stderr
        (self.repo / "base").write_text("main")
        self.git("add", "base")
        self.git("commit", "-qm", "Main")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        (self.repo / "first").write_text("first change")
        self.git("add", "first")
        self.assertEqual(note(), "")  # on the default branch's tip, nothing to compare
        self.git("switch", "-qc", "topic")
        self.git("commit", "-qm", "First change")
        (self.repo / "second").write_text("the next change")
        self.git("add", "second")
        self.assertIn("share none with the 1 commit(s) this branch adds to origin/main", note())
        (self.repo / "first").write_text("a follow-up")
        self.git("add", "first")
        self.assertEqual(note(), "")  # a follow-up to the branch's own change

    def commit_twice(self):
        (self.repo / "file").write_text("one")
        self.git("add", "file")
        self.git("commit", "-qm", "One")
        first = self.git("rev-parse", "HEAD")
        self.git("commit", "--allow-empty", "-qm", "Two")
        return first

    def test_the_package_passes_the_revision_after_a_separator(self):
        first = self.commit_twice()
        record = json.loads(self.review("evidence", "--legacy-command=[]", "--", "HEAD~1"))
        self.assertEqual(record["data"]["revision"], first)

    def test_a_deprecated_evidence_command_still_selects_its_revision(self):
        first = self.commit_twice()
        legacy = json.dumps(["python3", "tools/review.py", "evidence", "HEAD~1"])
        done = subprocess.run([sys.executable, HELPER, "evidence", "--legacy-command=" + legacy, "--", "HEAD"],
                              cwd=self.repo, capture_output=True, text=True, check=True)
        self.assertEqual(json.loads(done.stdout)["data"]["revision"], first)
        self.assertIn("deprecated", done.stderr)

    def test_a_deprecated_command_of_your_own_runs_as_the_producer(self):
        self.commit_twice()
        legacy = json.dumps([sys.executable, "-c", "print('{\"own\": 1}')"])
        out = self.review("evidence", "--legacy-command=" + legacy)
        self.assertEqual(json.loads(out), {"own": 1})

    def test_a_producer_whose_name_ends_like_the_helper_is_still_your_own(self):
        own = self.repo / "ocr-review.py"
        own.write_text("print('{\"own\": 2}')\n")
        out = self.review("evidence", "--legacy-command=" + json.dumps([sys.executable, str(own)]))
        self.assertEqual(json.loads(out), {"own": 2})

    def test_a_missing_producer_is_named_not_a_traceback(self):
        done = subprocess.run([sys.executable, HELPER, "evidence", "--legacy-command=" + json.dumps(["/nonexistent/x"])],
                              cwd=self.repo, capture_output=True, text=True, check=False)
        self.assertEqual(done.returncode, 1)
        self.assertIn("cannot run /nonexistent/x", done.stderr)
        self.assertNotIn("Traceback", done.stderr)

    def test_a_legacy_helper_command_without_evidence_is_a_usage_error(self):
        legacy = json.dumps(["python3", "review.py", "candidate"])
        done = subprocess.run([sys.executable, HELPER, "evidence", "--legacy-command=" + legacy],
                              cwd=self.repo, capture_output=True, text=True, check=False)
        self.assertEqual(done.returncode, 2)
        self.assertIn("set `revision`", done.stderr)


if __name__ == "__main__":
    unittest.main()
