"""Serve one authorized Seikika input job from a pinned SQLite snapshot."""

import json
import re
import sqlite3
import sys
from contextlib import closing
from pathlib import Path


# The operator owns this grant, database path and query. No SQL, paths,
# commands or network locations come from the report or a remote service.
GRANT = {
    "format": "seikika.input-job/1",
    "issuer": "warehouse",
    "component": ".",
    "portal": "org",
    "connector": "inventory",
    "procedure": "project-tiers-v1",
}


def unique(pairs):
    """Reject repeated JSON fields, including keys inside the roster."""
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate field")
    return obj


def authorize(job):
    """Accept only this operator's fixed query and credential scope."""
    if job.keys() != GRANT.keys() | {"task", "attempt", "state", "expected"}:
        raise ValueError("unsupported job")
    if any(job[name] != value for name, value in GRANT.items()):
        raise ValueError("unauthorized job")
    for name in ("task", "attempt"):
        if not re.fullmatch("[a-f0-9]{64}", job[name]):
            raise ValueError("invalid job identity")


def pull(job, database):
    """Read both the revision and the complete inventory in one transaction."""
    authorize(job)
    uri = database.resolve().as_uri() + "?mode=ro"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        db.execute("BEGIN")
        (snapshot,) = db.execute("SELECT state, captured FROM snapshot")
        state, captured = snapshot
        if job["state"] != state:
            raise ValueError("wrong revision")
        records = [
            {
                "type": "record",
                "kind": "project",
                "externalId": f"project:{name}",
                "observed_at": measured,
                "data": {"name": name, "tier": tier},
            }
            for name, tier, measured in db.execute(
                "SELECT name, tier, measured FROM inventory ORDER BY name"
            )
        ]
    # Never send a subset or disclose an extra subject to the caller.
    ids = [r["externalId"] for r in records]
    roster = job["expected"]
    if not isinstance(roster, dict) or roster.keys() != {"project"}:
        raise ValueError("unexpected kinds")
    allowed = roster["project"]
    if (
        not isinstance(allowed, list)
        or sorted(allowed) != ids
        or len(set(ids)) != len(ids)
    ):
        raise ValueError("unexpected inventory")
    return {
        "format": "seikika.input-result/1",
        "job": job,
        "status": "complete",
        "observed": captured,
        "records": records,
    }


def main():
    """Read one bounded job, write one complete result or fail with no output."""
    raw = sys.stdin.buffer.read(2 * 1024 * 1024 + 1)
    if len(raw) > 2 * 1024 * 1024:
        raise ValueError("job too large")
    job = json.loads(raw.decode("utf-8"), object_pairs_hook=unique)
    result = pull(job, Path(sys.argv[1]))
    print(json.dumps(result, allow_nan=False, separators=(",", ":")))


if __name__ == "__main__":
    try:
        main()
    except (AttributeError, TypeError, ValueError, KeyError, sqlite3.Error, OSError):
        sys.exit("inventory unavailable or unauthorized")
