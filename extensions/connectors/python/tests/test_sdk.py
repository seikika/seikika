"""Exercise the SDK's public callbacks through an in-memory stdio session."""

import io
import json
import os
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from seikika_connector import ConnectorError, RecordKind, read_config, serve


def exchange(reader, frames, **options):
    stdin = io.BytesIO(b"".join(json.dumps(frame).encode() + b"\n" for frame in frames))
    stdout = io.BytesIO()
    with (
        patch("sys.stdin", SimpleNamespace(buffer=stdin)),
        patch("sys.stdout", SimpleNamespace(buffer=stdout)),
    ):
        serve("inventory", "1.1.2", {"item": reader}, **options)
    return [json.loads(line) for line in stdout.getvalue().splitlines()]


RESYNC = {
    "type": "command",
    "command_id": "cmd_read",
    "command": "resync",
    "kinds": ["item"],
}


class ConfigTests(unittest.TestCase):
    def test_missing_and_nested_config(self):
        with patch.dict(os.environ, {}, clear=True):
            self.assertEqual(read_config(), {})
            os.environ["SEIKIKA_CONNECTOR_CONFIG"] = '{"a": [2, {"b": null}]}'
            self.assertEqual(read_config(), {"a": [2, {"b": None}]})

    def test_invalid_config_is_safe_to_report(self):
        for bad in (
            '{"secret":"private"',
            "null",
            "[]",
            "",
            '{"n": NaN}',
            '{"n": 1e999}',
        ):
            with (
                self.subTest(bad=bad),
                patch.dict(os.environ, SEIKIKA_CONNECTOR_CONFIG=bad),
            ):
                with self.assertRaises(ConnectorError) as failure:
                    read_config()
                self.assertEqual(failure.exception.code, "configuration")
                self.assertNotIn("private", str(failure.exception))

    def test_invalid_readers_fail_before_register(self):
        with self.assertRaises(ValueError):
            exchange(RecordKind(lambda: [], "invalid"), [])


class SessionTests(unittest.TestCase):
    def test_prepare_failure_emits_no_partial_snapshot_and_recovers(self):
        attempts = iter([False, True])

        def prepare():
            if not next(attempts):
                raise ValueError("private")

        rows = exchange(
            RecordKind(lambda: [("item:ok", {})]),
            [RESYNC, dict(RESYNC, command_id="cmd_again")],
            before_resync=prepare,
        )
        self.assertEqual(
            [r["status"] for r in rows if r["type"] == "complete"],
            ["failed", "succeeded"],
        )
        self.assertEqual(
            [r["command_id"] for r in rows if r["type"] == "snapshot_complete"],
            ["cmd_again"],
        )
        self.assertNotIn("private", str(rows))

    def test_retry_is_negotiated_on_each_connection(self):
        def scan():
            yield "item:1", {"ok": True}
            raise ConnectorError("busy", "Try again", retry_after=5)

        welcome = {
            "type": "welcome",
            "protocol": "v1",
            "features": ["unknown", "retry"],
        }
        for frames, negotiated in [
            ([RESYNC], False),
            ([{**welcome, "protocol": "v2"}, RESYNC], False),
            ([{**welcome, "features": ["retry", None]}, RESYNC], False),
            ([welcome, RESYNC], True),
        ]:
            with self.subTest(negotiated=negotiated, frames=frames):
                messages = exchange(RecordKind(scan), frames)
                self.assertEqual(
                    [m["type"] for m in messages],
                    ["register", "ack", "record", "complete"],
                )
                end = messages[-1]
                self.assertEqual(end["status"], "failed")
                self.assertEqual(end["counts"], {"records": 1, "not_found": 0})
                error = {"code": "busy", "message": "Try again"}
                if negotiated:
                    error.update(retryable=True, retry_after=5)
                self.assertEqual(end["errors"], [error])

    def test_retry_interval(self):
        for delay in (0, 86400):
            self.assertEqual(
                ConnectorError("busy", "Try again", retry_after=delay).retry_after,
                delay,
            )
        for bad in (-1, 86401, True, 1.2, "1"):
            with self.subTest(delay=bad), self.assertRaises(ValueError):
                ConnectorError("busy", "Try again", retry_after=bad)

    def test_invalid_payload_fails_only_its_command(self):
        for data in [
            {"name": "\ud800"},
            {"data": [{"1": 0, 1: "lost"}]},
            {"v": float("nan")},
            {"v": 2**64 + 1},
            {"v": 10**400},
        ]:
            calls = iter([data, {"ready": True}])
            messages = exchange(
                RecordKind(lambda: [("item:1", next(calls))]), [RESYNC, RESYNC]
            )
            self.assertEqual(
                [m["type"] for m in messages[1:]],
                ["ack", "complete", "ack", "record", "snapshot_complete", "complete"],
            )
            self.assertEqual(
                messages[2]["errors"], [{"code": "source", "message": "source failed"}]
            )
            self.assertEqual(messages[-1]["status"], "succeeded")

    def test_record_depth_counts_arrays_and_allows_the_host_boundary(self):
        # 125 arrays plus the outer data object reach the last accepted level.
        nested = "leaf"
        for _ in range(125):
            nested = [nested]
        calls = iter([{"v": [nested]}, {"v": nested}])
        messages = exchange(
            RecordKind(lambda: [("item:1", next(calls))]), [RESYNC, RESYNC]
        )
        self.assertEqual(
            [m["type"] for m in messages],
            [
                "register",
                "ack",
                "complete",
                "ack",
                "record",
                "snapshot_complete",
                "complete",
            ],
        )
        self.assertEqual(messages[2]["status"], "failed")
        self.assertEqual(messages[2]["errors"][0]["code"], "limit")
        self.assertEqual(messages[-1]["status"], "succeeded")

    def test_upstream_pipe_failure_does_not_end_session(self):
        def broken():
            raise BrokenPipeError("private upstream URL")

        messages = exchange(RecordKind(broken), [RESYNC, RESYNC])
        self.assertEqual(
            [m["type"] for m in messages],
            ["register", "ack", "complete", "ack", "complete"],
        )
        self.assertNotIn("private", str(messages))

    def test_unrepresentable_public_error_still_completes(self):
        def broken():
            raise ConnectorError("error", "\ud800")

        messages = exchange(RecordKind(broken), [RESYNC])
        self.assertEqual(messages[-1]["errors"][0]["code"], "limit")
