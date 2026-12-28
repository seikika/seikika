"""Serve pull record kinds on Seikika v1 stdio using Python 3.10+."""

import json
import math
import os
import re
import sys
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from datetime import datetime, timezone
from enum import Enum
from typing import Any, NoReturn

__all__ = [
    "DELETED",
    "ConnectorError",
    "Deleted",
    "RecordKind",
    "read_config",
    "serve",
]

MAX_FRAME = 8 * 1024 * 1024
# The enclosing record uses one of the Rust JSON reader's 127 container levels.
MAX_DATA_DEPTH = 126
ID = re.compile(r"[a-z0-9-]+:.+")
COMMAND_ID = re.compile(r"cmd_[A-Za-z0-9]+")
TIMESTAMP = re.compile(
    r"([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2})(?:\.([0-9]+))?"
    r"(Z|[+-](?:[01][0-9]|2[0-3]):[0-5][0-9])"
)


class ConnectorError(Exception):
    """A typed error whose code and message are safe to show to portal users."""

    def __init__(
        self, code: str, message: str, *, retry_after: int | None = None
    ) -> None:
        """Request redelivery after 0–86400 seconds on a host advertising retry."""
        if not isinstance(code, str) or not code or not isinstance(message, str):
            raise ValueError("expected an error code and a public message")
        if retry_after is not None and (
            type(retry_after) is not int or not 0 <= retry_after <= 86400
        ):
            raise ValueError("retry_after must be an integer from 0 to 86400 seconds")
        super().__init__(message)
        self.code = code
        self.retry_after = retry_after


def _reject_constant(_value: str) -> NoReturn:
    raise ValueError("invalid JSON number")


def _finite_float(value: str) -> float:
    number = float(value)
    if not math.isfinite(number):
        raise ValueError("JSON number out of range")
    return number


def read_config() -> dict[str, Any]:
    """Read the host's JSON configuration object. An unset variable returns {}.

    Raises ConnectorError with code configuration if the value is malformed.
    Validate source-specific settings before calling serve().
    """
    try:
        config = json.loads(
            os.environ.get("SEIKIKA_CONNECTOR_CONFIG", "{}"),
            parse_constant=_reject_constant,
            parse_float=_finite_float,
        )
        if isinstance(config, dict):
            return config
    except (ValueError, RecursionError):
        pass
    raise ConnectorError(
        "configuration", "SEIKIKA_CONNECTOR_CONFIG must be a JSON object"
    )


class _OutputClosed(BrokenPipeError):
    """The protocol pipe closed while writing. End the session."""


def _check_data(value: Any, ancestors: set[int]) -> None:
    # json.dumps silently converts integer keys to strings, which can overwrite a
    # real string key in the host. The host also parses numbers as i64/u64/f64.
    if not isinstance(value, (dict, list, tuple)):
        if isinstance(value, int) and not (-(2**63) <= value < 2**64):
            if int(float(value)) != value:
                raise ValueError("integer outside host precision")
        return
    identity = id(value)
    if identity in ancestors:
        raise ValueError("cyclic record data")
    if len(ancestors) == MAX_DATA_DEPTH:
        raise ConnectorError("limit", "record data exceeds 126 nested containers")
    ancestors.add(identity)
    if isinstance(value, dict):
        for key, child in value.items():
            if not isinstance(key, str):
                raise ValueError("expected a JSON object with string keys")
            _check_data(child, ancestors)
    else:
        for child in value:
            _check_data(child, ancestors)
    ancestors.remove(identity)


def _write(message: dict[str, Any]) -> None:
    frame = json.dumps(
        message, ensure_ascii=False, allow_nan=False, separators=(",", ":")
    ).encode("utf-8")
    if len(frame) > MAX_FRAME:
        raise ConnectorError("limit", "output frame exceeds 8 MiB")
    try:
        sys.stdout.buffer.write(frame + b"\n")
        sys.stdout.buffer.flush()
    except BrokenPipeError as error:
        raise _OutputClosed() from error


def _messages() -> Iterable[dict[str, Any]]:
    while line := sys.stdin.buffer.readline(MAX_FRAME + 2):
        payload = line.removesuffix(b"\n")
        if len(payload) > MAX_FRAME:
            raise ValueError("input frame exceeds 8 MiB")
        if not line.endswith(b"\n"):
            raise ValueError("unterminated input frame")
        try:
            message = json.loads(
                payload.decode("utf-8"),
                parse_constant=_reject_constant,
                parse_float=_finite_float,
            )
        except (ValueError, RecursionError):
            print("invalid JSON frame", file=sys.stderr)
            continue
        if isinstance(message, dict):
            yield message


class _DeadlinePassed(ConnectorError):
    """The command ran out of time, which ends it as cancelled and not as failed."""

    def __init__(self) -> None:
        super().__init__("deadline_exceeded", "command deadline elapsed")


def _check_deadline(deadline: datetime | None) -> None:
    if deadline is not None and datetime.now(timezone.utc) >= deadline:
        raise _DeadlinePassed()


def _deadline(command: dict[str, Any]) -> datetime | None:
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


class Deleted(Enum):
    """The type of DELETED."""

    DELETED = "deleted"


DELETED = Deleted.DELETED
"""In place of a record's data: the source says that it deleted this item. The portal
removes the record at once, however many go."""


@dataclass(frozen=True)
class RecordKind:
    """Yield (external ID, data) pairs for a full scan. An optional lookup
    returns None for a missing ID. Either gives DELETED instead of data for an item
    that the source reports as deleted. Raise an exception for a failed read.
    """

    scan: Callable[[], Iterable[tuple[str, dict[str, Any] | Deleted]]]
    lookup: Callable[[str], dict[str, Any] | Deleted | None] | None = None


def _where_it_failed(error: Exception) -> str:
    """Name an unexpected error and the code that raised it.

    Its message can hold a token or a private answer, so the log does not get it.
    """
    frames = []
    trace = error.__traceback__
    while trace is not None:
        name = os.path.basename(trace.tb_frame.f_code.co_filename)
        frames.append(f"{name}:{trace.tb_lineno}")
        trace = trace.tb_next
    where = " at ".join([type(error).__name__, *reversed(frames[-3:])])
    return f"{where}. Raise a ConnectorError to say why"


def _read(
    command: dict[str, Any],
    kinds: Mapping[str, RecordKind],
    counts: dict[str, int],
    before_resync: Callable[[], None] | None,
) -> None:
    verb = command.get("command")
    correlation = {"command_id": command["command_id"]}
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

    def record(kind: str, external_id: str, data: dict[str, Any] | Deleted) -> None:
        _check_deadline(deadline)
        if (
            not isinstance(external_id, str)
            or not ID.fullmatch(external_id)
            or not isinstance(data, (dict, Deleted))
        ):
            raise ConnectorError("source", "invalid source record")
        if isinstance(data, Deleted):
            _write(
                {
                    "type": "delete",
                    "kind": kind,
                    "externalId": external_id,
                    **correlation,
                }
            )
            counts["deletes"] = counts.get("deletes", 0) + 1
            return
        _check_data(data, set())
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
            raise ConnectorError("invalid_command", "expected kinds array of strings")
        if any(k not in kinds for k in requested):
            raise ConnectorError("unsupported", "unsupported command or kind")
        if before_resync is not None and requested:
            before_resync()
        for kind in dict.fromkeys(requested):
            _check_deadline(deadline)
            for external_id, data in kinds[kind].scan():
                record(kind, external_id, data)
            _check_deadline(deadline)
            _write({"type": "snapshot_complete", "kind": kind, **correlation})
    elif verb == "refresh":
        kind = command.get("kind")
        if not isinstance(kind, str) or kind not in kinds:
            raise ConnectorError("unsupported", "unsupported command or kind")
        lookup = kinds[kind].lookup
        if lookup is None:
            raise ConnectorError("unsupported", "unsupported command or kind")
        if "selector" in command or "since" in command:
            raise ConnectorError("unsupported", "unsupported refresh scope")
        ids = command.get("external_ids")
        if not isinstance(ids, list) or not all(isinstance(i, str) for i in ids):
            raise ConnectorError(
                "invalid_command", "expected external_ids array of strings"
            )
        for external_id in dict.fromkeys(ids):
            _check_deadline(deadline)
            result = lookup(external_id)
            _check_deadline(deadline)
            if result is None:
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
                record(kind, external_id, result)
    else:
        raise ConnectorError("unsupported", "unsupported command or kind")


def serve(
    name: str,
    version: str,
    kinds: Mapping[str, RecordKind],
    *,
    before_resync: Callable[[], None] | None = None,
) -> None:
    """Register the supplied kinds and serve serially until EOF. Bound upstream
    I/O inside the callbacks. Use before_resync to load one consistent
    snapshot for all requested kinds before emitting the first record.
    Only a successfully scanned kind receives a marker.
    """
    if os.environ.get("SEIKIKA_CONNECTOR_PROTOCOL", "v1") != "v1":
        raise ValueError("unsupported Seikika connector protocol")
    if not all(isinstance(x, str) and x.strip() for x in (name, version)):
        raise ValueError("expected a connector name and version")
    kinds = dict(kinds)
    if not kinds or not all(
        isinstance(k, str) and re.fullmatch("[a-z0-9-]+", k) for k in kinds
    ):
        raise ValueError("expected named record kinds")
    for reader in kinds.values():
        if not callable(reader.scan) or (
            reader.lookup is not None and not callable(reader.lookup)
        ):
            raise ValueError("expected a scan callback and optional lookup callback")
    _write(
        {
            "type": "register",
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
    retry = False
    for command in _messages():
        if command.get("type") == "welcome":
            features = command.get("features")
            if (
                command.get("protocol") == "v1"
                and isinstance(features, list)
                and all(isinstance(value, str) for value in features)
            ):
                retry = "retry" in features
            continue
        if command.get("type") != "command":
            continue
        cid = command.get("command_id")
        verb = command.get("command")
        if not isinstance(cid, str) or not (
            COMMAND_ID.fullmatch(cid)
            or (verb == "resync" and cid in ("report", "drive_resync"))
        ):
            continue
        if verb == "cancel":
            continue
        correlation = {"command_id": cid}
        _write({"type": "ack", **correlation})
        counts = {"records": 0, "not_found": 0}
        complete: dict[str, Any] = {"type": "complete", **correlation, "counts": counts}
        try:
            _read(command, kinds, counts, before_resync)
            complete["status"] = "succeeded"
        except _OutputClosed:
            raise
        except Exception as error:
            if not isinstance(error, ConnectorError):
                print(f"source failed: {_where_it_failed(error)}", file=sys.stderr)
            detail = (
                error
                if isinstance(error, ConnectorError)
                else ConnectorError("source", "source failed")
            )
            diagnostic: dict[str, Any] = {"code": detail.code, "message": str(detail)}
            if retry and detail.retry_after is not None:
                diagnostic.update(retryable=True, retry_after=detail.retry_after)
            late = isinstance(error, _DeadlinePassed)
            complete.update(
                status="cancelled" if late else "failed", errors=[diagnostic]
            )
        try:
            _write(complete)
        except (ConnectorError, UnicodeError):
            # A source-controlled public diagnostic can itself exceed the frame limit
            # or contain text that cannot be encoded. The host still needs a terminal.
            complete.update(
                status="failed",
                errors=[{"code": "limit", "message": "unrepresentable completion"}],
            )
            _write(complete)


if __name__ == "__main__":
    # A checkout also supports the starter. Single-file vendors use serve() directly.
    from pathlib import Path
    from runpy import run_path

    cli = Path(__file__).with_name("_scaffold.py")
    if not cli.is_file():
        sys.exit("Install seikika-connector to use the starter command.")
    run_path(str(cli), run_name="__main__")
