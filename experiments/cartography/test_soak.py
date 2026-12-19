"""Regression checks for missed refreshes and unverified recoveries."""

import json
from pathlib import Path
import tempfile
import subprocess
import sys
import unittest
from unittest.mock import patch
import soak

START = 1700000000
END = START + 7 * 86400


def row(slot):
    t = START + slot * 300
    sample = dict(
        slot=slot,
        started=t,
        finished=t + 10,
        status="published",
        stage="complete",
        resources=2,
        scopes=1,
        removed=0,
        removedLinks=0,
        age=5,
    )
    if slot % 288 == 0:
        sample.update(matched=2, restored=True)
    return sample


class Soak(unittest.TestCase):
    def test_week(self):
        rows = [row(i) for i in range(2016)]
        result = soak.audit(rows, START, END)
        self.assertEqual(result["status"], "finished")
        self.assertEqual(result["verifiedDays"], 7)
        self.assertEqual(result["longestGapSeconds"], 300)
        self.assertEqual(soak.audit(rows, START, END - 1)["status"], "running")
        rows[288] = {
            k: v for k, v in rows[288].items() if k not in ("matched", "restored")
        }
        self.assertEqual(soak.audit(rows, START, END)["missingDays"], 1)
        del rows[1:6]
        broken = soak.audit(rows, START, END)
        self.assertEqual(
            (broken["status"], broken["missed"], broken["longestGapSeconds"]),
            ("incomplete", 5, 1800),
        )

    def test_retry(self):
        failed = dict(row(0), stage="collect", status="held")
        self.assertEqual(
            soak.audit([failed], START, START + 20)["status"], "incomplete"
        )
        retry = dict(row(0), started=START + 12, finished=START + 25)
        result = soak.audit([failed, retry], START, START + 300)
        self.assertEqual(
            (result["successful"], result["failedAttempts"], result["missed"]),
            (1, 1, 0),
        )
        self.assertEqual(
            soak.audit([dict(row(0), finished=START + 300)], START, START + 300)[
                "missed"
            ],
            1,
        )

    def test_bad_evidence(self):
        for edit in (
            dict(matched=3),
            dict(restored=False),
            dict(age=901),
            dict(started=START - 1),
            dict(finished=END + 1),
            dict(status="held"),
            dict(slot=False),
            dict(removedLinks=1),
        ):
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                soak.audit([dict(row(0), **edit)], START, END)
        with self.assertRaises(ValueError):
            soak.audit([row(0), row(0)], START, END)

    def test_offline_and_cutoff(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch("soak.time.time", return_value=END),
            patch("soak.sample") as collect,
        ):
            root = Path(tmp)
            log = root / "samples.jsonl"
            log.write_text(json.dumps(row(0)) + "\n")
            self.assertEqual(soak.run(root, START, None)["missed"], 2015)
            self.assertFalse((root / "inventory.sqlite").exists())
            soak.run(root, START, Path("unused"))
            collect.assert_not_called()
            log.write_text('{"slot":1,"slot":2}')
            with self.assertRaises(ValueError):
                soak.run(root, START, None)

    def test_publication_guard(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch("soak.time.time", return_value=START + 10),
            patch("soak.sample", return_value=row(0)) as collect,
        ):
            for _ in range(2):
                self.assertEqual(
                    soak.run(Path(tmp), START, Path("plan"))["successful"], 1
                )
            collect.assert_called_once()

    def test_reject_unapproved_features_before_collection(self):
        plan = {
            "cloudflare": {
                "scopes": {"example": {"options": {"features": ["workers"]}}}
            }
        }
        with patch.dict(
            soak.R, load_plans=lambda paths: plan, publish=unittest.mock.Mock()
        ):
            failure = soak.sample(None, None, None, 0, True, START)
            self.assertEqual(failure["stage"], "plan")
            self.assertEqual(failure["error"], "ValueError")
            soak.R["publish"].assert_not_called()

    def test_bad_log_redacted_exit(self):
        with tempfile.TemporaryDirectory() as tmp:
            result = subprocess.run(
                [
                    sys.executable,
                    "-B",
                    soak.__file__,
                    "--state",
                    tmp,
                    "--start",
                    str(START),
                ],
                capture_output=True,
            )
            self.assertEqual(result.returncode, 2)
            self.assertEqual(json.loads(result.stdout)["status"], "incomplete")
            self.assertNotIn(tmp.encode(), result.stdout + result.stderr)
