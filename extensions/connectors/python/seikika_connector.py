"""Serve pull record kinds on Seikika v1 stdio using Python 3.10+."""

import json
import os
import re
import sys
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from datetime import datetime, timezone

MAX_FRAME = 8 * 1024 * 1024
ID = re.compile(r"[a-z0-9-]+:.+")
COMMAND_ID = re.compile(r"cmd_[A-Za-z0-9]+")
TIMESTAMP = re.compile(
    r"([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})(?:\.([0-9]+))?"
    r"(Z|[+-](?:[01][0-9]|2[0-3]):[0-5][0-9])"
)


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
            message = json.loads(
                payload.decode("utf-8"), parse_constant=_reject_constant
            )
        except (ValueError, RecursionError):
            print("invalid JSON frame", file=sys.stderr)
            continue
        if isinstance(message, dict) and message.get("type") == "command":
            cid = message.get("command_id")
            if isinstance(cid, str) and (
                COMMAND_ID.fullmatch(cid)
                or (
                    message.get("command") == "resync"
                    and cid in ("report", "drive_resync")
                )
            ):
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
        stamp = command["deadline"]
        match = TIMESTAMP.fullmatch(stamp) if isinstance(stamp, str) else None
        if match is None:
            raise ValueError()
        civil, fraction, offset = match.groups()
        # Python 3.10 accepts only three or six fractional digits.
        if fraction:
            civil += "." + fraction[:6].ljust(6, "0")
        return datetime.fromisoformat(civil + ("+00:00" if offset == "Z" else offset))
    except (AttributeError, ValueError):
        raise ConnectorError("invalid_command", "invalid deadline") from None


@dataclass(frozen=True)
class RecordKind:
    """Yield (external ID, data) pairs for a full scan. An optional lookup
    returns None for a missing ID. Raise an exception for a failed read.
    """

    scan: Callable[[], Iterable[tuple[str, dict]]]
    lookup: Callable[[str], dict | None] | None = None


def serve(name: str, version: str, kinds: Mapping[str, RecordKind]) -> None:
    """Register the supplied kinds and serve serially until EOF. Bound upstream
    I/O inside the callbacks. Only a successfully scanned kind receives a marker.
    """
    if os.environ.get("SEIKIKA_CONNECTOR_PROTOCOL", "v1") != "v1":
        raise ValueError("unsupported Seikika connector protocol")
    kinds = dict(kinds)
    if not kinds or not all(re.fullmatch("[a-z0-9-]+", k) for k in kinds):
        raise ValueError("expected named record kinds")
    _write(
        {
            "type": "register",
            "protocol": "v1",
            "connector": name,
            "version": version,
            "instance": f"{name}-{os.getpid()}",
            "capabilities": {
                "resync": sorted(kinds),
                "refresh": {
                    k: ["external_ids"]
                    for k, v in kinds.items()
                    if v.lookup is not None
                },
                "max_concurrency": 1,
            },
        }
    )
    for command in _commands():
        verb = command.get("command")
        if verb == "cancel":
            continue
        correlation = {"command_id": command["command_id"]}
        _write({"type": "ack", **correlation})
        counts = {"records": 0, "not_found": 0}
        complete = {"type": "complete", **correlation, "counts": counts}
        try:
            if verb == "refresh" and (
                "deadline" not in command
                or command.get("priority")
                not in ("interactive", "verification", "freshness", "background")
            ):
                raise ConnectorError(
                    "invalid_command", "refresh requires priority and deadline"
                )
            deadline = _deadline(command)
            _check_deadline(deadline)

            def record(kind, external_id, data):
                _check_deadline(deadline)
                if (
                    not isinstance(external_id, str)
                    or not ID.fullmatch(external_id)
                    or not isinstance(data, dict)
                ):
                    raise ConnectorError("source", "invalid source record")
                _write(
                    {
                        "type": "record",
                        "kind": kind,
                        "externalId": external_id,
                        "data": data,
                        **correlation,
                    }
                )
                counts["records"] += 1

            if verb == "resync":
                requested = command.get("kinds")
                if not isinstance(requested, list) or not all(
                    isinstance(k, str) for k in requested
                ):
                    raise ConnectorError(
                        "invalid_command", "expected kinds array of strings"
                    )
                if any(k not in kinds for k in requested):
                    raise ConnectorError("unsupported", "unsupported command or kind")
                for kind in dict.fromkeys(requested):
                    _check_deadline(deadline)
                    for external_id, data in kinds[kind].scan():
                        record(kind, external_id, data)
                    _check_deadline(deadline)
                    _write({"type": "snapshot_complete", "kind": kind, **correlation})
            elif verb == "refresh":
                kind = command.get("kind")
                source = kinds.get(kind) if isinstance(kind, str) else None
                if source is None or source.lookup is None:
                    raise ConnectorError("unsupported", "unsupported command or kind")
                if "selector" in command or "since" in command:
                    raise ConnectorError("unsupported", "unsupported refresh scope")
                ids = command.get("external_ids")
                if not isinstance(ids, list) or not all(
                    isinstance(i, str) for i in ids
                ):
                    raise ConnectorError(
                        "invalid_command", "expected external_ids array of strings"
                    )
                for external_id in dict.fromkeys(ids):
                    _check_deadline(deadline)
                    data = source.lookup(external_id)
                    _check_deadline(deadline)
                    if data is None:
                        _write(
                            {
                                "type": "not_found",
                                "kind": kind,
                                "externalId": external_id,
                                **correlation,
                            }
                        )
                        counts["not_found"] += 1
                    else:
                        record(kind, external_id, data)
            else:
                raise ConnectorError("unsupported", "unsupported command or kind")
            complete["status"] = "succeeded"
        except BrokenPipeError:
            raise
        except Exception as error:
            detail = (
                error
                if isinstance(error, ConnectorError)
                else ConnectorError("source", "source failed")
            )
            complete.update(
                status="failed", errors=[{"code": detail.code, "message": str(detail)}]
            )
        _write(complete)
