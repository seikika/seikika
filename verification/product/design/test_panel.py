"""Controlled design judgments and counterexamples, independent of any real audience."""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from panel import DIMENSIONS, assess, unique

HERE = Path(__file__).resolve().parent
STD = HERE.parents[2] / "standards"
CLI = sys.argv.pop(1)


def fixture():
    def round_for(label):
        reviews = [dict(reviewer=f"{label}{n}", ratings={k: [3, "image 1"] for k in DIMENSIONS},
                        tasks={k: ["success", "image 1"] for k in ("T1", "T2", "T3")},
                        findings=[], opportunities=["show progress", "restore focus", "explain gaps"])
                   for n in range(3)]
        return dict(brief="a" * 64, render=label * 64, targets=["U8", "J2"], probes=True, reviews=reviews)
    return dict(previous=round_for("b"), current=round_for("c"))


class Panel(unittest.TestCase):
    def verify(self, record, expected):
        with tempfile.TemporaryDirectory() as folder:
            subject = Path(folder) / "panel.json"
            subject.write_text(json.dumps(record))
            proc = subprocess.run([CLI, "run", STD / "design-panel.yaml", subject,
                                   "--profile", STD / "design-panel.contract.yaml", "--json",
                                   "--", sys.executable, "-B", HERE / "panel.py"], capture_output=True)
            self.assertEqual(proc.returncode, {"pass": 0, "fail": 1, "unknown": 2}[expected], proc.stderr)
            self.assertEqual(json.loads(proc.stdout)["status"], expected)

    def test_one_dimension_cannot_buy_another(self):
        record = fixture()
        self.verify(record, "pass")
        reviews = record["current"]["reviews"]
        for worse, better in [("U8", "J2"), ("J2", "U8")]:
            for r, value in zip(reviews, [0, 2, 4], strict=True):
                r["ratings"][worse][0] = value
                r["ratings"][better][0] = 4
            result = assess(record)
            self.assertEqual(result["declines"], [worse])
            self.assertEqual(result["medians"][worse], 2)
            self.verify(record, "fail")

    def test_boundary_and_blockers(self):
        record = fixture()
        current = record["current"]
        self.verify({"current": current}, "unknown")
        for key, value in (("probes", None), ("brief", "b" * 64), ("targets", ["J2"])):
            self.verify({**record, "current": {**current, key: value}}, "unknown")
        self.verify({**record, "current": {**current, "probes": False}}, "fail")
        self.verify({"current": current, "previous": current}, "unknown")
        for dimension in DIMENSIONS:
            partial = deepcopy(record)
            del partial["current"]["reviews"][0]["ratings"][dimension]
            self.assertNotIn("targeted_declines", assess(partial)["facts"])
        self.verify(partial, "unknown")
        current["reviews"].pop()
        self.verify(record, "unknown")
        current["reviews"][0]["findings"].append([3, "The error cannot be recovered."])
        self.verify(record, "fail")

    def test_invalid_input(self):
        with self.assertRaises(ValueError):
            json.loads('{"U1": 1, "U1": 4}', object_pairs_hook=unique)
        for score in (-1, 5, True, 2.5):
            record = fixture()
            record["current"]["reviews"][0]["ratings"]["J1"][0] = score
            with self.assertRaises(ValueError):
                assess(record)
        record = fixture()
        record["current"]["reviews"][0]["reviewer"] = " C1 "
        with self.assertRaises(ValueError):
            assess(record)


if __name__ == "__main__":
    unittest.main()
