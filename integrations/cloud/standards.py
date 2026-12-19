"""Audit organization evidence alongside a fresh Cloudflare inventory. No defaults for approvals."""

import argparse
import math
from pathlib import Path
import re

from workers import read_workers
from refresh import HOST, check, decode, encode, health, latest, load_plans, store

STORAGE = {"kv", "d1", "bucket", "durable-object", "queue"}


def audit(scope, snapshot, policy, records):
    """Require one schedule and deployment record per Worker and exact protected approvals."""
    check(snapshot["scope"] == scope == policy["account"], "different account")
    check("workers" in snapshot["features"], "need Worker inventory")
    scripts = {row["key"].split("/", 1)[1] for row in snapshot["script"]}
    evidence = {}
    for frame in records:
        data = frame["data"]
        key = (frame["kind"], data["worker"])
        check(frame["type"] == "record" and key not in evidence, "duplicate record")
        evidence[key] = data
    expected = {
        (kind, name)
        for name in scripts
        for kind in ("worker-schedules", "worker-deployments")
    }
    check(set(evidence) == expected, "incomplete Worker evidence")
    failures = []
    for name in sorted(scripts):
        crons = evidence["worker-schedules", name]["cron"]
        check(
            isinstance(crons, list)
            and all(isinstance(c, str) and c.strip() for c in crons),
            "invalid schedules",
        )
        for expr in crons:
            purpose = policy["schedules"].get(name, {}).get(expr)
            if not isinstance(purpose, str) or not purpose.strip():
                failures.append(["cron-purpose", name, expr])
        recent = evidence["worker-deployments", name]["recent"]
        check(isinstance(recent, list) and recent, "unknown rollout")
        versions = recent[0]["versions"]
        check(isinstance(versions, list) and versions, "unknown versions")
        shares = [v["percentage"] for v in versions]
        check(
            all(type(v) in (int, float) and 0 <= v <= 100 for v in shares)
            and math.isclose(math.fsum(shares), 100, rel_tol=0, abs_tol=1e-8)
            and len({v["versionId"] for v in versions}) == len(versions),
            "incomplete rollout",
        )
        for version in versions:
            uid = version["versionId"]
            check(isinstance(uid, str) and uid, "invalid version")
            commit = policy["revisions"].get(name, {}).get(uid, "")
            if not re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", commit):
                failures.append(["deployment-revision", name, uid])
    for kind in sorted(STORAGE):
        feature = "r2" if kind == "bucket" else kind
        if feature not in snapshot["features"]:
            continue
        for row in snapshot[kind]:
            days = policy["retentionDays"].get(row["key"])
            if type(days) is not int or days <= 0:
                failures.append(["retention-approval", row["key"]])
    return failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("state", "plan", "policy", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    try:
        plans = load_plans([args.plan])
        (scope,) = plans["cloudflare"]["scopes"]
        with store(args.state) as db:
            health(db, plans)
            item = latest(db)[1]
            snapshot = item["snapshots"]["cloudflare"]
            raw = snapshot["scopes"][scope]
            workers = [row["key"].split("/", 1)[1] for row in raw["script"]]
            evidence = read_workers(scope, workers)
            health(db, plans)
        violations = audit(scope, raw, decode(args.policy.read_bytes()), evidence)
        violations.extend(decode(f) for f in item["findings"])
        HOST["publish"](
            args.out,
            dict(violations=violations, coverage=snapshot["scopes"][scope]["features"]),
        )
        print(
            encode(
                dict(status="fail" if violations else "pass", findings=len(violations))
            )
        )
        return int(bool(violations))
    except Exception:
        print(encode(dict(status="unknown")))
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
