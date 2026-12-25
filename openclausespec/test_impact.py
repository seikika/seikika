"""Exercise semantic claims against the reference evaluator."""

from itertools import product
import json
from pathlib import Path
from random import Random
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
        self.assertEqual(conflict["counterexamples"], [
            dict(left="pass", right="fail", facts={"x": 3}),
            dict(left="fail", right="pass", facts={"x": 0}),
        ])
        self.assertIn("a pass, b fail", "\n".join(impact.describe_scan(report)))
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
        cases = []
        for rule in rules:
            if rule:
                outcomes = [decide(rule, f) for f in facts]
                passes = {i for i, status in enumerate(outcomes) if status == "pass"}
                cases.append((dict(require=rule, evidence="v1"), passes, outcomes))
        self.assertEqual(len(cases), 143)
        for (a, left, old), (b, right, new) in product(cases, repeat=2):
            result = impact.compare(a, b)
            self.assert_changes(a, b, result["counterexamples"], facts, old, new)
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

    def assert_changes(self, a, b, rows, facts, old, new):
        # Independent exhaustive oracle, including missing and mistyped facts.
        expected = {}
        for x, y, f in zip(old, new, facts, strict=True):
            if x != y:
                expected[x, y] = min(len(f), expected.get((x, y), len(f)))
        self.assertEqual(len(rows), len(expected), (a, b))
        for row in rows:
            f = row["facts"]
            pair = decide(a["require"], f), decide(b["require"], f)
            self.assertEqual(pair, (row["previous"], row["proposed"]))
            self.assertEqual(len(f), expected.pop(pair), (a, b, row))

    def test_three_fact_domain(self):
        def obj(values):
            return {k: v for k, v in zip("abc", values, strict=True) if v is not None}

        rng = Random(800)
        numbers = [0, 1, 2, 3, 4, MAX - 1, MAX]
        values = [None, False, True, *numbers]
        tests = values + [{op: n} for op in ("min", "max") for n in numbers]
        # Include a representative inside the gap between 4 and MAX - 1.
        facts = [obj(v) for v in product(values + [5], repeat=3)]
        for _ in range(500):
            a, b = (dict(require=obj(rng.choices(tests, k=3)), evidence="v1") for _ in range(2))
            old = [decide(a["require"], f) for f in facts]
            new = [decide(b["require"], f) for f in facts]
            self.assert_changes(a, b, impact.compare(a, b)["counterexamples"], facts, old, new)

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
        self.assertEqual(impact.compare(old, new), dict(relation="different_contract", recollect=True))

    def test_sparse_changes_scale_with_keys(self):
        a, b = clause("a", False), clause("a", 0)
        shared = {f"key{i}": True for i in range(500)}
        a["require"].update(shared)
        b["require"].update(shared)
        rows = impact.compare(a, b)["counterexamples"]
        self.assertIn(dict(previous="fail", proposed="unknown", facts={"x": True}), rows)
        self.assertIn(dict(previous="unknown", proposed="fail", facts={"x": 1}), rows)
        self.assertIn(dict(previous="pass", proposed="unknown", facts={**shared, "x": False}), rows)
        self.assertIn(dict(previous="unknown", proposed="pass", facts={**shared, "x": 0}), rows)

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
            self.assertIn(b'https://a/a pass, https://a/b unknown', text.stdout)
            changed = Path(directory) / "edited"
            changed.write_text(a.read_text().replace("x: true", "x: 1"))
            self.assertIn(
                b"Synthetic fail -> unknown",
                subprocess.check_output([*cli, "diff", a, changed, "--format", "text"]),
            )
            self.assertIn(
                b"equivalent",
                subprocess.check_output([*cli, "diff", a, a, "--format", "text"]),
            )
            for command in (["diff", a, b], ["analyze", write("c", "-1")]):
                result = subprocess.run([*cli, *command], capture_output=True)
                self.assertEqual(result.returncode, 2)
