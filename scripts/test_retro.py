#!/usr/bin/env python3
"""Tests for retro.py: causes read from logs, and the counts of a summary.

    python3 scripts/test_retro.py      (mise run test:retro)
"""

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retro


def run(conclusion, attempt=1):
    return {"conclusion": conclusion, "run_attempt": attempt}


def job(step, cause=None):
    return {"workflow": "ci", "job": "rust", "step": step, "cause": cause, "minutes": 2, "url": "u/" + step}


class Retro(unittest.TestCase):
    def test_a_log_names_the_machinery_only_when_it_failed(self):
        self.assertEqual(retro.cause_of("HTTP 403: API rate limit exceeded for installation"), "GitHub API quota")
        self.assertEqual(retro.cause_of("OSError: [Errno 28] No space left on device"), "disk full")
        self.assertIsNone(retro.cause_of("test result: FAILED. 3 passed; 1 failed"))

    def test_counts(self):
        runs = [run("success"), run("success", 3), run("failure"), run("cancelled"), run("skipped"), run(None)]
        jobs = [job("a"), job("a", "disk full"), job("b", "log not readable")]
        issues = [
            {"number": 2, "title": "new", "created_at": "2026-12-02T"},
            {"number": 1, "title": "old", "created_at": "2026-12-01T"},
            {"number": 3, "title": "pr", "created_at": "2026-12-01T", "pull_request": {}},
        ]
        s = retro.summary(runs, jobs, issues, "1")
        self.assertEqual((s["runs"], s["failed"], s["cancelled"], s["reruns"]), (4, 1, 1, 2))
        # A log that could not be read is neither the machinery's fault nor the change's.
        self.assertEqual((s["failedJobs"], s["failedByMachinery"], s["unreadLogs"]), (3, 1, 1))
        self.assertEqual((s["steps"][0]["failures"], s["steps"][0]["where"]), (2, "ci / rust / a"))
        self.assertEqual([i["number"] for i in s["friction"]], [1, 2])
        self.assertIn("| 1 (33%) |", retro.text(s))

    def test_no_failures(self):
        self.assertIn("| 0 (none) |", retro.text(retro.summary([run("success")], [], [], "1")))


if __name__ == "__main__":
    unittest.main()
