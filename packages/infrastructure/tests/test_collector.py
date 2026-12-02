"""Boundary cases for a CI producer that joins evidence to an independent inventory."""

import copy
import json
from datetime import datetime, timedelta, timezone
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from collect import indexed, records


class CollectorTest(unittest.TestCase):
    def setUp(self):
        self.now = datetime(2026, 1, 1, tzinfo=timezone.utc)
        self.stack = dict(
            id="west",
            title="Archive",
            framework="OpenTofu",
            owner="storage",
            environment="prod",
            target="aws/1/west",
            revision="a" * 40,
            durable=True,
            policyRevision="c" * 40,
        )
        self.receipt = dict(
            self.stack,
            environment="prod",
            target="aws/1/west",
            revision="a" * 40,
            observedAt=self.now.isoformat(),
            detail="release job 93",
            controls={
                "policy": {
                    "passed": False,
                    "detail": "policy pack v3",
                    "findings": ["bucket-1:owner", "bucket-2:owner"],
                }
            },
        )

    def record(self, **changes):
        return next(
            records(
                {"west": self.stack},
                {"west": dict(self.receipt, **changes)},
                self.now,
                60,
            )
        )["data"]

    def test_valid(self):
        self.assertEqual(
            self.record()["controls"]["policy"]["findings"],
            ["bucket-1:owner", "bucket-2:owner"],
        )

    def test_scope_and_time(self):
        for change in (
            {"revision": "b" * 40},
            {"target": "aws/1/east"},
            {"environment": "test"},
            {"owner": "other"},
            {"framework": "Terraform"},
            {"durable": False},
            {"durable": 1},
            {"policyRevision": "b" * 40},
            {"observedAt": (self.now - timedelta(seconds=61)).isoformat()},
            {"observedAt": (self.now + timedelta(seconds=1)).isoformat()},
        ):
            with self.subTest(change=change):
                self.assertNotIn("controls", self.record(**change))
        missing = next(records({"west": self.stack}, {}, self.now, 60))
        self.assertEqual(missing["externalId"], "stack:west")
        self.assertNotIn("controls", missing["data"])

    def test_previous_contract(self):
        del self.receipt["policyRevision"]
        self.assertNotIn("controls", self.record())
        del self.stack["policyRevision"]
        data = self.record()
        self.assertEqual(data["id"], "west")
        self.assertIn("policyRevision", data["detail"])
        self.assertNotIn("controls", data)

    def test_corrupt_or_ambiguous(self):
        for inventory, receipts in [
            ({}, {}),
            ({"west": self.stack, "east": dict(self.stack, id="east")}, {}),
            ({"west": dict(self.stack, revision="main")}, {}),
            ({"west": dict(self.stack, owner=" ")}, {}),
            ({"west": self.stack}, {"east": self.receipt}),
        ]:
            with self.subTest(inventory=inventory), self.assertRaises(ValueError):
                list(records(inventory, receipts, self.now, 60))
        for value in ["false", None, 0]:
            with self.assertRaises(ValueError):
                self.record(controls={"policy": {"passed": value, "detail": "job 93"}})
        wrong = copy.deepcopy(self.receipt["controls"])
        wrong["policy"]["passed"] = True
        with self.assertRaises(ValueError):
            self.record(controls=wrong)

    def test_observed_at_without_a_timezone_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "timezone-qualified observedAt"):
            self.record(observedAt="2026-01-01T00:00:00")

    def test_duplicate_record(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "receipts.json"
            path.write_text(json.dumps([self.receipt, self.receipt]))
            with self.assertRaises(ValueError):
                indexed(path)


if __name__ == "__main__":
    unittest.main()
