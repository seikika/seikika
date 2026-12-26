"""Exercise the adapter before checking the advisory levels in the example portal."""

import json
from pathlib import Path
import unittest

from records import record, require_gold


def suite(name, flips, status):
    failures = [[status, "tests.yaml", "example", status]] if status else []
    return {"set": name, "flips": flips, "failures": failures}


def mutation(rule, *sets):
    return record({"card": "demo", "rule": rule, "op": "true", "sets": sets})


class WitnessTests(unittest.TestCase):
    def test_portal_inputs(self):
        fixture = Path(__file__).parent / "tests/fixtures/mutations.ndjson"
        expected = [json.loads(line) for line in fixture.read_text().splitlines()]
        self.assertEqual(
            expected,
            [
                mutation("unseen", suite("", [], "false")),
                mutation("survived", suite("", ["a"], None)),
                mutation("error", suite("", ["a"], "error")),
                mutation("caught", suite("", ["a"], "false")),
            ],
        )

    def test_gate_rejects_empty_and_duplicate_evidence(self):
        row = mutation("caught", suite("", ["a"], "false"))
        for invalid in ([], [row, row]):
            with self.assertRaisesRegex(SystemExit, "nonempty, unique"):
                require_gold(invalid)

    def test_gate_requires_explicit_rejection(self):
        good = mutation("caught", suite("", ["a"], "false"))
        error = mutation("error", suite("", ["b"], "error"))
        require_gold([good])
        with self.assertRaisesRegex(SystemExit, "1 of 2 mutations below gold"):
            require_gold([good, error])

    def test_no_credit_across_sets(self):
        data = mutation("cross", suite("", ["a"], None), suite("release", [], "false"))[
            "data"
        ]
        self.assertTrue(data["witness"])
        self.assertFalse(data["rejection"])

    def test_later_rejection_has_its_own_witness(self):
        data = mutation(
            "both", suite("", ["a"], "error"), suite("release", ["b"], "false")
        )["data"]
        self.assertEqual(data["witness"], "release / b")
        self.assertTrue(data["rejection"].startswith("release / "))


if __name__ == "__main__":
    unittest.main()
