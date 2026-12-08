"""Boundary cases for a CI producer that joins evidence to an independent inventory."""

import contextlib
import copy
import io
import json
from datetime import datetime, timedelta, timezone
from pathlib import Path
import runpy
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import collect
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

    def test_input_file_must_contain_an_array(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "receipts.json"
            path.write_text(json.dumps(self.receipt))
            with self.assertRaisesRegex(ValueError, r"receipts\.json must contain an array"):
                indexed(path)

    def test_inventory_rejects_invalid_durability_and_policy_revision(self):
        for changes, message in (
            ({"durable": 1}, "requires a boolean durability commitment"),
            ({"policyRevision": "main"}, "requires an immutable policyRevision"),
        ):
            with self.subTest(changes=changes), self.assertRaisesRegex(ValueError, message):
                list(records({"west": dict(self.stack, **changes)}, {}, self.now, 60))

    def test_receipt_rejects_malformed_and_unsupported_controls(self):
        for controls, message in (
            ([], "requires a control map"),
            ({"unknown": {"passed": True, "detail": "job 93"}}, "unsupported control unknown"),
        ):
            with self.subTest(controls=controls), self.assertRaisesRegex(ValueError, message):
                self.record(controls=controls)

    def test_a_producer_of_your_own_runs_instead_of_the_inputs(self):
        with tempfile.TemporaryDirectory() as temp:
            marker = Path(temp) / "ran"
            own = [sys.executable, "-c", f"open({str(marker)!r}, 'w').close(); raise SystemExit(3)"]
            argv = ["collect.py", "missing.json", "missing.json", "--producer=" + json.dumps(own)]
            with mock.patch.object(sys, "argv", argv), contextlib.redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit) as done:
                    collect.main()
            self.assertEqual(done.exception.code, 3)
            self.assertTrue(marker.exists())

    def test_a_command_that_names_the_bundled_adapter_runs_the_pinned_one_with_its_arguments(self):
        with tempfile.TemporaryDirectory() as temp:
            inventory, receipts = Path(temp) / "inventory.json", Path(temp) / "receipts.json"
            inventory.write_text(json.dumps([self.stack]))
            receipts.write_text(json.dumps([]))
            old = ["python3", ".seikika/package/collect.py", str(inventory), str(receipts), "--max-age", "60"]
            argv = ["collect.py", "inventory.json", "receipts.json", "--producer=" + json.dumps(old)]
            out, err = io.StringIO(), io.StringIO()
            with mock.patch.object(sys, "argv", argv), contextlib.redirect_stdout(out), \
                    contextlib.redirect_stderr(err):
                collect.main()
            self.assertEqual(json.loads(out.getvalue())["externalId"], "stack:west")
            self.assertIn("drop command", err.getvalue())
            args, command = collect.arguments(["a", "b", "--producer=" + json.dumps(old)])
            self.assertEqual((args.max_age, command), (60, []))
            own, command = collect.arguments(["a", "b", "--producer=" + json.dumps(["tools/my-collect.py"])])
            self.assertEqual(command, ["tools/my-collect.py"])

    def test_a_missing_producer_is_named_not_a_traceback(self):
        argv = ["collect.py", "a", "b", "--producer=" + json.dumps(["/nonexistent/producer"])]
        with mock.patch.object(sys, "argv", argv), self.assertRaises(SystemExit) as done:
            collect.main()
        self.assertIn("cannot run /nonexistent/producer", str(done.exception.code))

    def test_a_producer_that_is_not_a_json_list_of_strings_is_a_usage_error(self):
        for bad in ["[x", '"cat"', "[1]"]:
            with mock.patch.object(sys, "argv", ["collect.py", "a", "b", "--producer=" + bad]), \
                    contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as done:
                collect.main()
            self.assertEqual(done.exception.code, 2, bad)

    def test_without_a_producer_the_inputs_become_records(self):
        with tempfile.TemporaryDirectory() as temp:
            inventory, receipts = Path(temp) / "inventory.json", Path(temp) / "receipts.json"
            inventory.write_text(json.dumps([self.stack]))
            receipts.write_text(json.dumps([]))
            out = io.StringIO()
            argv = [str(collect.__file__), str(inventory), str(receipts), "--max-age=60"]
            with mock.patch.object(sys, "argv", argv), contextlib.redirect_stdout(out):
                runpy.run_path(collect.__file__, run_name="__main__")
            record = json.loads(out.getvalue())
            self.assertEqual(record["externalId"], "stack:west")
            self.assertEqual(record["data"]["detail"], "No observation for this stack")
            self.assertNotIn("controls", record["data"])

if __name__ == "__main__":
    unittest.main()
