"""Exercise semantic claims against the reference evaluator."""

from itertools import product
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import impact
from reference import decide

MAX = 2**64 - 1


def clause(name, test, contract="v1"):
    return {"id": name, "require": {"x": test}, "evidence": contract}


class ImpactTests(unittest.TestCase):
    def test_scan(self):
        a = clause("a", {"min": 3})
        b = clause("b", {"max": 2})
        c = clause("c", {"min": 1})
        d = clause("d", 0, "v2")
        report = impact.analyze([d, c, a, b])
        self.assertEqual(report["compared_pairs"], 3)
        conflict, redundant = report["findings"]
        self.assertEqual(conflict["kind"], "contradiction")
        self.assertEqual(conflict["facts"], ["x"])
        self.assertEqual(redundant["implied"], "c")
        self.assertEqual(impact.analyze([a, b, c, d]), report)
        with self.assertRaises(ValueError):
            impact.analyze([a, a])

    def test_types_and_bounds(self):
        tests = [
            True,
            False,
            0,
            1,
            2,
            MAX,
            {"min": 0},
            {"min": 2},
            {"min": MAX},
            {"max": 0},
            {"max": 1},
            {"max": MAX},
        ]
        # One representative of every region separated by these thresholds.
        facts = [{}] + [{"x": x} for x in [False, True, 0, 1, 2, 3, MAX - 1, MAX]]
        for a, b in product(tests, repeat=2):
            old, new = clause("a", a), clause("a", b)
            diff = impact.compare(old, new)

            def passes(rule):
                return {
                    i
                    for i, f in enumerate(facts)
                    if decide(rule["require"], f) == "pass"
                }

            left, right = passes(old), passes(new)
            self.assertEqual(bool(diff["conflicts"]), not (left & right))
            self.assertEqual(diff["previous_only"] is None, left <= right)
            self.assertEqual(diff["proposed_only"] is None, right <= left)
            for side, source, target in (
                ("previous_only", old, new),
                ("proposed_only", new, old),
            ):
                example = diff[side]
                if example is not None:
                    self.assertEqual(decide(source["require"], example), "pass")
                    self.assertNotEqual(decide(target["require"], example), "pass")

    def test_joint_requirements(self):
        old, new = clause("a", 1), clause("a", 1)
        new["require"]["y"] = True
        result = impact.compare(old, new)
        self.assertEqual(result["relation"], "stronger")
        self.assertEqual(decide(new["require"], result["previous_only"]), "unknown")
        old["require"]["z"] = False
        self.assertEqual(impact.compare(old, new)["relation"], "incomparable")
        self.assertFalse(impact.compare(old, new)["conflicts"])
        new["evidence"] = "v2"
        self.assertTrue(impact.compare(old, new)["recollect"])

    def test_changed_inputs(self):
        for key in ("receipt_sha256", "expected_sha256"):
            with patch.object(
                impact, "assess", side_effect=[{"a": {}}, {"a": {key: "new"}}]
            ):
                with self.assertRaisesRegex(ValueError, "changed during replay"):
                    impact.replay("cli", Path(__file__), [("x", "a"), ("y", "b")])

    def test_cli(self):
        with tempfile.TemporaryDirectory() as directory:

            def write(name, test):
                path = Path(directory) / name
                path.write_text(
                    f"id: https://a/{name}\nmust: M\nwhy: W\nfix: F\n"
                    f"evidence: https://a/v1\nrequire: {{x: {test}}}\n"
                )
                return path

            a, b = write("a", "true"), write("b", "1")
            cli = [sys.executable, "-B", impact.__file__]
            result = subprocess.run([*cli, "analyze", a, b], capture_output=True)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(
                json.loads(result.stdout)["findings"][0]["kind"], "contradiction"
            )
            for command in (["diff", a, b], ["analyze", write("c", "-1")]):
                result = subprocess.run([*cli, *command], capture_output=True)
                self.assertEqual(result.returncode, 2)
