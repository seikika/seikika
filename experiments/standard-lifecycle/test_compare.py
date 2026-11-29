"""Regression tests for slot identity and the denominator in the comparative endpoint."""

import tempfile
import unittest
from pathlib import Path

from compare import compare
from lifecycle import write


class TestComparison(unittest.TestCase):
    def test_missing_and_relabelled_reports(self):
        pairs = [{"native": f"n{i}", "seikika": f"s{i}"} for i in range(3)]
        registration = {"pairs": pairs, "bankHash": "bank"}
        with tempfile.TemporaryDirectory() as tmp:
            reports = Path(tmp)
            result = compare(registration, reports)
            self.assertEqual(result["teamsPerArm"], 3)
            self.assertEqual(result["successes"], {"native": 0, "seikika": 0})
            for slot in ("s0", "s1"):
                report = {"slot": slot, "arm": "seikika", "bankHash": "bank",
                          "primarySuccess": True, "agreement": {}, "diagnostics": {},
                          "findings": {}, "cases": [], "stages": {}}
                write(reports / (slot + ".json"), report)
            self.assertTrue(compare(registration, reports)["barMet"])
            write(reports / "n0.json", report)
            with self.assertRaisesRegex(ValueError, "identity"):
                compare(registration, reports)
            write(reports / "n0.json", {**report, "slot": "n0", "arm": "native"})
            self.assertFalse(compare(registration, reports)["barMet"])
            write(reports / "s0.json", report)
            with self.assertRaisesRegex(ValueError, "identity"):
                compare(registration, reports)


if __name__ == "__main__":
    unittest.main()
