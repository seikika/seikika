"""Challenge the comparison harness independently of the Lean installation."""

from copy import deepcopy
import json
import unittest

import differential as diff


class DifferentialTests(unittest.TestCase):
    def test_internal_relations_and_unsigned_neighbors(self):
        for rule in ({"min": 0}, {"max": diff.MAX}, {"min": 3}, {"max": 3}):
            old = dict(diff.edition({"additional": True, "n": rule}),
                       evidence="https://example.org/recollect")
            original = deepcopy(old)
            cases = list(diff.amendments(old))
            self.assertEqual(old, original)
            self.assertEqual({label for label, _ in cases},
                             {"stronger", "weaker", "equivalent", "incomparable", "different_contract"})
            op, value = next(iter(rule.items()))
            neighbors = set()
            for label, case in cases:
                self.assertEqual(diff.impact.compare(**case)["relation"], label)
                for side in diff.SIDES:
                    diff.load_clause(json.dumps(case[side]).encode())
                test = case["proposed"]["require"].get("n")
                if isinstance(test, dict) and test != rule:
                    neighbors.add(test[op])
            self.assertEqual(neighbors, {n for n in [value-1, value+1] if 0 <= n <= diff.MAX})

    def test_incomparable_edits_can_overlap_or_have_multiple_conflicts(self):
        for rules, sizes in [({"x": 0}, [0, 1]), ({"x": True, "y": {"min": 2}}, [0, 1, 1, 2])]:
            cases = diff.amendments(diff.edition(rules))
            self.assertEqual(sorted(len(diff.reference_conflicts(case)) for relation, case in cases
                                    if relation == "incomparable"), sizes)

    def test_two_readers_can_agree_on_a_truncated_list(self):
        case = diff.pair({"x": 0, "y": False, "z": {"min": 2}},
                         {"x": False, "y": 0, "z": {"max": 2}})
        self.assertEqual(diff.reference_conflicts(case), ["x", "y"])

        def truncated(batch):
            return [dict(r, conflicts=r["conflicts"][:1]) for r in diff.python_reports(batch)]

        with self.assertRaisesRegex(ValueError, "reference evaluator"):
            diff.check([case], truncated, truncated, costs=False)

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
        case = next(case for case in diff.generated()
                    if case["previous"]["evidence"] != case["proposed"]["evidence"])
        with self.assertRaises(ValueError):
            diff.canonical(case, dict(relation="different_contract", recollect=1))
