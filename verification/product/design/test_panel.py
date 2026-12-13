"""Controlled design judgments and counterexamples, independent of any real audience."""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from panel import DIMENSIONS, assess, unique
from quality import quality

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
    def verify(self, record, expected, slug="design-panel"):
        adapter = "panel" if slug == "design-panel" else "quality"
        contract = "design-panel" if adapter == "panel" else "experience-quality"
        with tempfile.TemporaryDirectory() as folder:
            subject = Path(folder) / "panel.json"
            subject.write_text(json.dumps(record))
            proc = subprocess.run([CLI, "run", STD / f"{slug}.yaml", subject,
                                   "--profile", STD / f"{contract}.contract.yaml", "--json",
                                   "--", sys.executable, "-B", HERE / f"{adapter}.py"], capture_output=True)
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

    def test_activity_does_not_establish_quality(self):
        record = fixture()
        for panel in record.values():
            for r in panel["reviews"]:
                r["ratings"]["J2"][0] = 1
        self.verify(record, "pass")
        current = record["current"]
        trial = dict(current=current, interaction_task="T3")
        self.verify(trial, "unknown", "experience-quality")
        limited = deepcopy(trial)
        for review in limited["current"]["reviews"]:
            review["ratings"]["J3"][0] = 1
        self.verify(limited, "fail", "experience-quality")
        trial["interactions"] = {
            f"c{i}": dict(render=current["render"], task="T3", trace=str(i) * 64,
                          action="copy", feedback="confirmation", recovery="back")
            for i in range(3)}
        self.verify(trial, "fail", "experience-quality")
        for r in current["reviews"]:
            r["ratings"]["J2"][0] = 4
        self.verify(trial, "pass", "experience-quality")
        self.verify(trial, "unknown", "product-excellence")
        benefit = dict(render=current["render"], brief=current["brief"], task="T3",
                       evidence="d" * 64, source="simulation", owner="lead",
                       finding="Transferred the matching edition", confirmed=True)
        trial["benefit"] = benefit
        self.verify(trial, "unknown", "product-excellence")
        benefit["source"] = "human"
        self.verify(trial, "pass", "product-excellence")
        for wrong in [dict(task="T1"), dict(owner=" C2 "), dict(evidence="0" * 64)]:
            with self.assertRaises(ValueError):
                quality(dict(trial, benefit=benefit | wrong))
        benefit["confirmed"] = False
        self.verify(trial, "fail", "product-excellence")
        benefit["brief"] = "f" * 64
        with self.assertRaises(ValueError):
            quality(trial)
        del trial["benefit"]
        current["reviews"][0]["tasks"]["T1"][0] = "partial"
        self.verify(trial, "fail", "experience-quality")
        trial["interactions"]["c1"]["trace"] = "0" * 64
        with self.assertRaises(ValueError):
            quality(trial)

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
