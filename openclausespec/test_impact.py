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

    def test_two_fact_domain(self):
        # All 143 nonempty rules over these two keys, both directions.
        # 4 and MAX-1 represent the interval between 3 and MAX.
        def objects(values):
            for pair in product(values, repeat=2):
                yield {k: v for k, v in zip("xy", pair) if v is not None}

        values = [None, False, True, 0, 1, 2, 3, MAX]
        facts = list(objects(values + [4, MAX - 1]))
        rules = objects(values + [{"min": 1}, {"max": 2}, {"max": 0}, {"min": MAX}])
        cases = [
            (
                dict(require=r, evidence="v1"),
                {i for i, f in enumerate(facts) if decide(r, f) == "pass"},
            )
            for r in rules
            if r
        ]
        self.assertEqual(len(cases), 143)
        for (a, left), (b, right) in product(cases, repeat=2):
            result = impact.compare(a, b)
            relation = (
                "equivalent"
                if left == right
                else "stronger"
                if left > right
                else "weaker"
                if left < right
                else "incomparable"
            )
            self.assertEqual(result["relation"], relation, (a, b))
            self.assertEqual(bool(result["conflicts"]), left.isdisjoint(right))
            for side, source, target, difference in (
                ("previous_only", a, b, left - right),
                ("proposed_only", b, a, right - left),
            ):
                example = result[side]
                self.assertEqual(example is not None, bool(difference))
                if example is not None:
                    self.assertEqual(decide(source["require"], example), "pass")
                    self.assertNotEqual(decide(target["require"], example), "pass")

    def test_collective(self):
        a, b, c = clause("a", {"min": 3}), clause("b", {"max": 3}), clause("c", 3)
        report = impact.analyze([a, b, c])
        self.assertEqual(
            report["findings"][-1],
            dict(kind="collective", evidence="v1", sources=["a", "b"], implied="c"),
        )
        self.assertIn(
            "a and b together imply c", "\n".join(impact.describe_scan(report))
        )
        # An empty intersection must never imply arbitrary clauses.
        conflict = impact.analyze([a, b, c, clause("d", True)])
        self.assertEqual(conflict["skipped_collective"], ["v1"])
        self.assertFalse(any(f["kind"] == "collective" for f in conflict["findings"]))

    def test_multiple_sources(self):
        a, b, c = clause("a", True), clause("b", 1), clause("c", True)
        b["require"] = {"y": 1}
        c["require"]["y"] = 1
        self.assertEqual(
            impact.analyze([a, b, c])["findings"][-1]["sources"], ["a", "b"]
        )
        c["require"]["z"] = {"min": 0}
        self.assertFalse(
            any(
                f["kind"] == "collective" for f in impact.analyze([a, b, c])["findings"]
            )
        )

    def test_partition_before_enumeration(self):
        groups = [clause(str(i), 0, str(i // 2)) for i in range(100)]
        with patch.object(impact, "combinations", wraps=impact.combinations) as pairs:
            report = impact.analyze(groups)
        self.assertEqual(pairs.call_count, 50)
        self.assertEqual(report["compared_pairs"], 50)
        self.assertEqual(len(report["findings"]), 50)
        self.assertIn("one subject", report["assumption"])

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
            text = subprocess.run(
                [*cli, "analyze", a, b, "--format", "text"], capture_output=True
            )
            self.assertEqual(text.returncode, 1)
            self.assertIn(b'conflict on ["x"]', text.stdout)
            self.assertIn(
                b"equivalent",
                subprocess.check_output([*cli, "diff", a, a, "--format", "text"]),
            )
            for command in (["diff", a, b], ["analyze", write("c", "-1")]):
                result = subprocess.run([*cli, *command], capture_output=True)
                self.assertEqual(result.returncode, 2)
