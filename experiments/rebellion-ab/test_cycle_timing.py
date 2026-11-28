"""Timing remains interpretable for short runs, failed hearings and incomplete handoffs."""
from datetime import datetime, timezone
import os
from pathlib import Path
import tempfile
import unittest

from cycle_timing import measure
from workbench import write


class CycleTimingTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        root = Path(self.tmp.name)
        self.paths = [root / role for role in ("child", "steward", "adopter")]
        for run, name, start, end in zip(self.paths, ("score.json", "hearing-score.json", "hearing-score.json"),
                                         (100, 106, 112), (104, 110, 116)):
            run.mkdir()
            write(run / "start.json", {"utc": self.date(start)})
            write(run / "finish.json", {"finished": self.date(end), "wallSeconds": 4, "source": "test-monotonic"})
            write(run / name, {"mechanicalPass": True})
            journal = run / "project/.seikika/rebellion-cases"
            journal.mkdir(parents=True)
            events = [{"command": {"caseId": "example", "action": "reject"}, "recordedAt": 102}]
            if run == self.paths[-1]:
                events.append({"command": {"caseId": "example", "action": "verify"}, "recordedAt": 114})
            write(journal / "case.json", {"events": events})
            if run != self.paths[0]:
                write(run / "setup.json", {"caseId": "example"})

    @staticmethod
    def date(seconds):
        return datetime.fromtimestamp(seconds, timezone.utc).isoformat()

    def test_audit_endpoint_and_attribution(self):
        write(self.paths[-1] / "hearing-score.json", {"mechanicalPass": True, "auditCompletedUtc": self.date(117)})
        r = measure(*self.paths)
        self.assertEqual(r["status"], "complete")
        self.assertEqual(r["initialStartToRecordedVerificationSeconds"], 14)
        self.assertEqual(r["recordedDeclarationToVerificationSeconds"], 12)
        self.assertEqual(r["initialStartToAdopterFinishSeconds"], 16)
        self.assertEqual(r["initialStartToAuditSeconds"], 17)
        self.assertEqual(r["recordedDeclarationToAuditSeconds"], 15)
        self.assertEqual(r["subjectWallSeconds"], 12)
        self.assertEqual(r["coordinatorGapTotalSeconds"], 5)
        self.assertEqual(r["auditCompletionSource"], "coordinator-audit-completion")

    def test_missing_clocks_and_failed_steward_stay_visible(self):
        write(self.paths[1] / "hearing-score.json", {"mechanicalPass": False})
        (self.paths[1] / "finish.json").unlink()
        r = measure(*self.paths)
        self.assertEqual(r["status"], "failed")
        self.assertEqual([p["status"] for p in r["phases"]], ["passed", "failed", "passed"])
        self.assertIsNone(r["subjectWallSeconds"])
        self.assertIsNone(r["initialStartToAuditSeconds"])
        self.assertIsNone(r["coordinatorGapTotalSeconds"])
        self.assertEqual(r["coordinatorGapsSeconds"]["childFinishToStewardStart"], 2)

    def test_legacy_mtime_is_explicit(self):
        os.utime(self.paths[-1] / "hearing-score.json", times=(117, 117))
        self.assertEqual(measure(*self.paths)["status"], "incomplete")
        r = measure(*self.paths, legacy_final_audit_mtime=True)
        self.assertEqual(r["initialStartToAuditSeconds"], 17)
        self.assertEqual(r["auditCompletionSource"], "explicit-first-generation-score-file-mtime")

    def test_reject_unrelated_or_unverified_cycles(self):
        write(self.paths[1] / "setup.json", {"caseId": "elsewhere"})
        r = measure(*self.paths, legacy_final_audit_mtime=True)
        self.assertEqual(r["status"], "incomplete")
        self.assertFalse(r["sameDeclaredCaseAcrossPhases"])

    def test_clock_reversal_cannot_create_negative_latency(self):
        write(self.paths[1] / "start.json", {"utc": self.date(102)})
        with self.assertRaisesRegex(ValueError, "out of order"):
            measure(*self.paths)


if __name__ == "__main__":
    unittest.main()
