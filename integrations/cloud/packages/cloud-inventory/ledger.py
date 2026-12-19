"""Track logical findings across complete reports for one portal. No implicit resolution."""

from collections import Counter
import json
import sqlite3
import sys
import time
from pathlib import Path


def findings(scores):
    for card in ("cloud-resource", "workload"):
        for entity, row in scores.get(card, {}).items():
            expected = (
                {"accountable", "scoped"}
                if card == "cloud-resource"
                else {"review-access", "accountable"}
            )
            if not expected.issubset(row["rules"]):
                raise ValueError("incomplete scorecard")
            for rule, status in row["rules"].items():
                if status == "pass":
                    continue
                if status != "fail":
                    raise ValueError(f"indeterminate rule {card}/{rule}")
                if (card, rule) == ("cloud-resource", "scoped"):
                    raise ValueError("missing cloud scope")
                if (card, rule) != ("workload", "review-access"):
                    yield card, rule, entity
                    continue
                evidence = row["evidence"][rule]
                if not evidence:
                    raise ValueError("no path evidence")
                for services, pod, account, grant, _owner in evidence:
                    if (
                        not isinstance(services, list)
                        or not services
                        or pod != entity
                        or not all(
                            isinstance(item, str) and item
                            for item in (*services, account, grant)
                        )
                    ):
                        raise ValueError("invalid grant path")
                    for service in services:
                        yield card, rule, pod, service, account, grant


def reconcile(report, now):
    """Check both report projections and the population measured by each source."""
    if (
        report["format"] != "seikika-report/v1"
        or report["fixtures"] is not False
        or report["skippedConnectors"] != []
    ):
        raise ValueError("expected a complete report from the runner")
    scores = report["scores"]
    for card in ("cloud-coverage", "cloud-resource", "workload"):
        rows = scores.get(card, {})
        summary = report["results"].get(card, {})
        if rows.keys() != summary.keys():
            raise ValueError("report lost decisions")
        for name, row in rows.items():
            failures = {
                k: len(row["evidence"][k])
                for k, v in row["rules"].items()
                if v == "fail"
            }
            if any(n == 0 for n in failures.values()):
                raise ValueError("missing finding evidence")
            if (
                failures != summary[name].get("failing", {})
                or row["level"] != summary[name]["level"]
            ):
                raise ValueError("score and result disagree")
    scopes = scores["cloud-coverage"]
    if not scopes or not scores.get("cloud-resource"):
        raise ValueError("refuse an empty inventory")
    counts = Counter()
    pods = set()
    for key in scores["cloud-resource"]:
        provider, scope, kind, native = key.removeprefix("cloud-resource:").split(
            "/", 3
        )
        sid = f"cloud-scope:{provider}/{scope}"
        if not key.startswith("cloud-resource:") or sid not in scopes or not native:
            raise ValueError("invalid resource scope")
        counts[sid] += 1
        if provider == "kubernetes":
            if kind != "workload":
                raise ValueError("invalid workload identity")
            pods.add(f"pod:{scope}/{native}")
    if pods != set(scores.get("workload", {})):
        raise ValueError("workload identities differ from inventory")
    observed = {}
    for sid, row in scopes.items():
        if row["rules"] != {"reconciled": "pass", "timestamped": "pass"}:
            raise ValueError("scope coverage unknown")
        values = row["values"]
        stamp = values["timestamped"]
        expected = values["reconciled"]
        if type(expected) not in (float, int) or expected != counts[sid]:
            raise ValueError("incomplete scoped inventory")
        if type(stamp) not in (float, int) or not 0 <= now - stamp <= 900:
            raise ValueError("stale or future observation")
        observed[sid] = stamp
    return observed


def update(db, report):
    observed = reconcile(report, time.time())
    scores = report["scores"]
    domain = json.dumps([report["portal"], sorted(observed)])
    current = {json.dumps(key) for key in findings(scores)}
    db.execute(
        "CREATE TABLE IF NOT EXISTS runs(id INTEGER PRIMARY KEY, domain TEXT, recorded TEXT DEFAULT CURRENT_TIMESTAMP)"
    )
    db.execute(
        "CREATE TABLE IF NOT EXISTS seen(run INTEGER, finding TEXT, PRIMARY KEY(run,finding))"
    )
    db.execute(
        "CREATE TABLE IF NOT EXISTS observations(scope TEXT PRIMARY KEY, stamp REAL NOT NULL)"
    )
    with db:
        db.execute("BEGIN IMMEDIATE")
        prior = db.execute(
            "SELECT id,domain FROM runs ORDER BY id DESC LIMIT 1"
        ).fetchone()
        if prior and domain != prior[1]:
            raise ValueError("scope changed, review and start a separate ledger")
        previous = dict(db.execute("SELECT scope,stamp FROM observations"))
        if previous and (
            previous.keys() != observed.keys()
            or any(stamp < previous[key] for key, stamp in observed.items())
        ):
            raise ValueError("out-of-order observations")
        db.executemany(
            "INSERT OR REPLACE INTO observations VALUES (?,?)", observed.items()
        )
        old = {
            r[0]
            for r in db.execute(
                "SELECT finding FROM seen WHERE run=?", (prior[0] if prior else 0,)
            )
        }
        run = db.execute("INSERT INTO runs(domain) VALUES(?)", (domain,)).lastrowid
        db.executemany("INSERT INTO seen VALUES(?,?)", ((run, key) for key in current))
    return {
        "run": run,
        "added": [json.loads(k) for k in sorted(current - old)],
        "noLongerObserved": [json.loads(k) for k in sorted(old - current)],
    }


if __name__ == "__main__":
    from collect import decode

    if len(sys.argv) != 3:
        sys.exit("usage: python3 ledger.py history.sqlite report.json")
    try:
        with sqlite3.connect(sys.argv[1]) as db:
            delta = update(db, decode(Path(sys.argv[2]).read_bytes()))
        print(json.dumps(delta, indent=2))
    except (
        TypeError,
        KeyError,
        AttributeError,
        ValueError,
        OSError,
        sqlite3.Error,
        RecursionError,
        OverflowError,
    ) as exc:
        print(f"incomplete evidence: {exc}", file=sys.stderr)
        sys.exit(2)
    sys.exit(int(bool(delta["added"] or delta["noLongerObserved"])))
