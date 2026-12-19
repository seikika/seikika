"""One read-only Cloudflare sample, or an offline audit of seven days of samples."""

import argparse
import json
import os
from pathlib import Path
import ssl
import tempfile
import time

import cloudflare_live as live

R = live.REFRESH
INTERVAL = 300
DAY = 86400 // INTERVAL
TOTAL = 7 * DAY


def require(test):
    if not test:
        raise ValueError("invalid soak evidence")


def audit(rows, start, now):
    """Count closed time slots, never attempts. Include leading and trailing gaps."""
    require(type(start) is int and type(now) is int and 0 < start <= now)
    closed = min(TOTAL, (now - start) // INTERVAL)
    good = set()
    verified = set()
    failures = 0
    ends = [start]
    previous = start
    for row in rows:
        slot, began, end = (row[k] for k in ("slot", "started", "finished"))
        require(all(type(n) is int for n in (slot, began, end)))
        require(0 <= slot < TOTAL and slot == (began - start) // INTERVAL)
        require(previous <= began <= end <= now and slot not in good)
        previous = end
        if row["stage"] != "complete" or end >= start + (slot + 1) * INTERVAL:
            failures += 1
            continue
        require(row["status"] == "published" and "error" not in row)
        require(type(row["age"]) is int and 0 <= row["age"] <= 900)
        require(type(row["resources"]) is int and row["resources"] > 0)
        require(row["scopes"] == 1 and row["removed"] == row["removedLinks"] == 0)
        if "matched" in row or "restored" in row:
            require(type(row["matched"]) is int and row["matched"] == row["resources"])
            require(row["restored"] is True)
            verified.add(slot // DAY)
        good.add(slot)
        ends.append(end)
    ends.append(min(now, start + TOTAL * INTERVAL))
    gap = max(b - a for a, b in zip(ends, ends[1:]))
    missed = len(set(range(closed)) - good)
    missing_days = len(set(range(closed // DAY)) - verified)
    status = "finished" if closed == TOTAL else "running"
    if missed or missing_days or gap > 900 or (rows and rows[-1]["slot"] not in good):
        status = "incomplete"
    elif failures:
        status = "recovered" if closed == TOTAL else "retry-recorded"
    return dict(
        status=status,
        successful=len(good),
        expected=TOTAL,
        closed=closed,
        missed=missed,
        failedAttempts=failures,
        verifiedDays=len(verified),
        missingDays=missing_days,
        longestGapSeconds=gap,
    )


def verify(db, plans, directory):
    import httpx
    from cloudflare import Cloudflare

    (scope,) = plans["cloudflare"]["scopes"]
    with Cloudflare(
        api_token=os.environ["CLOUDFLARE_API_TOKEN"],
        base_url="https://api.cloudflare.com/client/v4",
        http_client=httpx.Client(
            follow_redirects=False, verify=ssl.create_default_context()
        ),
        max_retries=1,
        timeout=20,
    ) as client:
        (account,) = client.accounts.list()
        require(account.id == scope)
        ids = live.expected(client, scope)
    item = R["latest"](db)[1]
    live.compare(scope, ids, item)
    with tempfile.TemporaryDirectory(dir=directory) as temp:
        backup = Path(temp) / "inputs"
        checksum = R["backup"](db, plans, backup)["checksum"]
        with R["store"](Path(temp) / "restore") as recovered:
            R["restore"](recovered, plans, backup, checksum)
            R["health"](recovered, plans)
            copy = R["latest"](recovered)[1]
            live.compare(scope, ids, copy)
            for key in ("records", "links", "findings", "stamps"):
                require(item[key] == copy[key])
    return len(ids)


def sample(db, directory, plan, slot, daily, now):
    row = dict(slot=slot, started=now, stage="plan")
    try:
        plans = R["load_plans"]([plan])
        require(
            list(plans) == ["cloudflare"] and len(plans["cloudflare"]["scopes"]) == 1
        )
        (target,) = plans["cloudflare"]["scopes"].values()
        options = target["options"]
        require(set(options) == {"features"})
        require(
            set(options["features"])
            == {"access", "identity", "iam", "workers", *live.CF["EXTRA"]}
        )
        row["stage"] = "collect"
        result = R["publish"](db, plans)
        for key in (
            "status",
            "attempt",
            "resources",
            "scopes",
            "findings",
            "removed",
            "removedLinks",
        ):
            row[key] = result[key]
        require(result["status"] == "published")
        row["stage"] = "health"
        R["health"](db, plans)
        row["age"] = R["metrics"](db, plans)["oldestSeconds"]
        if daily:
            row["stage"] = "verify"
            row["matched"] = verify(db, plans, directory)
            row["restored"] = True
        row["stage"] = "complete"
    except Exception as exc:
        row["error"] = type(exc).__name__
    row["finished"] = int(time.time())
    return row


def run(root, start, plan):
    if not plan:
        ledger = root / "samples.jsonl"
        require(ledger.is_file() and not ledger.is_symlink())
        rows = [R["decode"](line) for line in ledger.read_bytes().splitlines()]
        return audit(rows, start, int(time.time()))
    with R["store"](root) as db:
        ledger = root / "samples.jsonl"
        require(not ledger.is_symlink())
        rows = (
            [R["decode"](line) for line in ledger.read_bytes().splitlines()]
            if ledger.exists()
            else []
        )
        now = int(time.time())
        result = audit(rows, start, now)
        slot = (now - start) // INTERVAL
        if slot < TOTAL and not any(
            r["slot"] == slot and r["stage"] == "complete" for r in rows
        ):
            daily = not any(
                r["slot"] // DAY == slot // DAY
                and r["finished"] < start + (r["slot"] + 1) * INTERVAL
                and r.get("restored")
                and r["stage"] == "complete"
                for r in rows
            )
            row = sample(db, root, plan, slot, daily, now)
            with ledger.open("a") as stream:
                stream.write(json.dumps(row) + "\n")
                stream.flush()
                os.fsync(stream.fileno())
            result = audit(rows + [row], start, int(time.time()))
        return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state", type=Path, required=True)
    parser.add_argument(
        "--start", type=int, required=True, help="fixed Unix epoch seconds"
    )
    parser.add_argument(
        "--plan", type=Path, help="enable one live collection, otherwise audit only"
    )
    args = parser.parse_args()
    os.umask(0o077)
    try:
        output = run(args.state, args.start, args.plan)
    except Exception as exc:
        output = dict(status="incomplete", error=type(exc).__name__)
    print(json.dumps(output))
    raise SystemExit(2 if output["status"] == "incomplete" else 0)
