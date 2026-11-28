"""Serve a single pull record kind on Seikika v1 stdio using Python 3.10+."""

import json
import os
import re
import sys
from collections.abc import Callable, Iterable
from datetime import datetime, timezone

MAX_FRAME = 8 * 1024 * 1024
ID = re.compile(r"[a-z0-9-]+:.+", re.DOTALL)


class ConnectorError(Exception):
    """A typed error whose code and message are safe to show to portal users."""

    def __init__(self, code: str, message: str):
        super().__init__(message)
        self.code = code


def _write(message):
    frame = json.dumps(message, allow_nan=False, separators=(",", ":")).encode()
    if len(frame) > MAX_FRAME:
        raise ConnectorError("limit", "output frame exceeds 8 MiB")
    sys.stdout.buffer.write(frame + b"\n")
    sys.stdout.buffer.flush()


def _commands():
    while line := sys.stdin.buffer.readline(MAX_FRAME + 2):
        payload = line.removesuffix(b"\n")
        if len(payload) > MAX_FRAME:
            raise ValueError("input frame exceeds 8 MiB")
        if not line.endswith(b"\n"):
            raise ValueError("unterminated input frame")
        try:
            message = json.loads(payload.decode("utf-8"), parse_constant=_reject_constant)
        except (ValueError, RecursionError):
            print("invalid JSON frame", file=sys.stderr)
            continue
        if isinstance(message, dict) and message.get("type") == "command":
            if isinstance(message.get("command_id"), str) and message["command_id"]:
                yield message


def _reject_constant(_value):
    raise ValueError("invalid JSON number")


def _check_deadline(deadline):
    if deadline is not None and datetime.now(timezone.utc) >= deadline:
        raise ConnectorError("deadline", "command deadline elapsed")


def _deadline(command):
    if "deadline" not in command:
        return None
    try:
        value = datetime.fromisoformat(command["deadline"].replace("Z", "+00:00"))
        if value.tzinfo is None:
            raise ValueError()
        return value
    except (AttributeError, ValueError):
        raise ConnectorError("invalid_command", "invalid deadline") from None


def serve(name: str, version: str, kind: str,
          scan: Callable[[], Iterable[tuple[str, dict]]],
          lookup: Callable[[str], dict | None]) -> None:
    """Register and serve until EOF. Yield (external ID, data) pairs for a full
    scan. Return None from lookup for an absent ID. Bound upstream I/O inside
    your callbacks. A failed scan never marks its kind complete.
    """
    if not re.fullmatch("[a-z0-9-]+", kind):
        raise ValueError("invalid record kind")
    _write({"type": "register", "connector": name, "version": version,
            "instance": f"{name}-{os.getpid()}", "capabilities": {
                "resync": [kind], "refresh": {kind: ["external_ids"]}, "max_concurrency": 1}})
    for command in _commands():
        verb = command.get("command")
        if verb == "cancel":
            continue
        correlation = {"command_id": command["command_id"]}
        _write({"type": "ack", **correlation})
        counts = {"records": 0, "not_found": 0}
        complete = {"type": "complete", **correlation, "counts": counts}
        try:
            deadline = _deadline(command)
            _check_deadline(deadline)

            def record(external_id, data):
                _check_deadline(deadline)
                if not isinstance(external_id, str) or not ID.fullmatch(external_id) or not isinstance(data, dict):
                    raise ConnectorError("source", "invalid source record")
                _write({"type": "record", "kind": kind, "externalId": external_id,
                        "data": data, **correlation})
                counts["records"] += 1

            if verb == "resync" and command.get("kinds") == [kind]:
                for external_id, data in scan():
                    record(external_id, data)
                _check_deadline(deadline)
                _write({"type": "snapshot_complete", "kind": kind, **correlation})
            elif verb == "refresh" and command.get("kind") == kind:
                if "selector" in command or "since" in command:
                    raise ConnectorError("unsupported", "unsupported refresh scope")
                ids = command.get("external_ids")
                if not isinstance(ids, list) or not all(isinstance(i, str) for i in ids):
                    raise ConnectorError("invalid_command", "expected external_ids array of strings")
                for external_id in dict.fromkeys(ids):
                    _check_deadline(deadline)
                    data = lookup(external_id)
                    _check_deadline(deadline)
                    if data is None:
                        _write({"type": "not_found", "kind": kind, "externalId": external_id, **correlation})
                        counts["not_found"] += 1
                    else:
                        record(external_id, data)
            else:
                raise ConnectorError("unsupported", "unsupported command or kind")
            complete["status"] = "succeeded"
        except BrokenPipeError:
            raise
        except Exception as error:
            detail = error if isinstance(error, ConnectorError) else ConnectorError("source", "source failed")
            complete.update(status="failed", errors=[{"code": detail.code, "message": str(detail)}])
        _write(complete)
