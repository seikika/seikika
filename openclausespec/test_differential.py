"""Challenge the comparison harness independently of the Lean installation."""

from copy import deepcopy
import json
import unittest

import differential as diff


class DifferentialTests(unittest.TestCase):
    def test_shrink_retains_nonempty_replayable_editions(self):
        case = diff.pair({"x": True, "y": 3}, {"x": 4, "y": 3})

        def broken(batch):
            reports = diff.python_reports(batch)
            for row in reports:
                if "x" in row["conflicts"]:
                    row["conflicts"] = []
            return reports

        def costs(batch):
            rows = diff.python_reports(batch)
            for row in rows:
                del row["previous_only"], row["proposed_only"]
                for change in row["counterexamples"]:
                    change["size"] = len(change.pop("facts"))
            return rows

        with self.assertRaisesRegex(ValueError, "Replay pair") as failure:
            diff.check([case], costs, broken)
        reduced = json.loads(str(failure.exception).split("Replay pair: ")[1])
        self.assertEqual(json.dumps(reduced), json.dumps(diff.pair({"x": False}, {"x": 0})))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            diff.check([case], costs, lambda batch: [])

    def test_bad_witness_and_bad_cost(self):
        case = diff.pair({"x": True}, {"x": True, "y": {"min": 2}})
        expected = dict(relation="stronger", conflicts=[], counterexamples=[
            dict(previous="pass", proposed="unknown", size=1),
            dict(previous="pass", proposed="fail", size=2),
            dict(previous="unknown", proposed="fail", size=1),
        ])
        diff.check([case], lambda _: [expected])
        report, = diff.python_reports([case])
        for mutation in ({"previous_only": {"x": 1}}, {"relation": "weaker"},
                         {"counterexamples": []}, {"conflicts": ["x"]}):
            with self.assertRaises(ValueError):
                diff.check([case], lambda batch: [expected] * len(batch),
                           lambda batch: [{**report, **mutation}] * len(batch))
        for facts in ({"x": 1}, {"x": True, "unused": 0}, {"x": True, "y": 2**64}):
            bad = deepcopy(report)
            row = next(r for r in bad["counterexamples"] if r["proposed"] == "unknown")
            row["facts"] = facts
            with self.assertRaises(ValueError):
                diff.check([case], lambda batch: [expected] * len(batch),
                           lambda batch: [bad] * len(batch))

    def test_recollection_requires_boolean(self):
        case = diff.pair({"x": 0}, {"x": True})
        case["previous"]["evidence"] += "/old"
        with self.assertRaises(ValueError):
            diff.canonical(case, dict(relation="different_contract", recollect=1))
