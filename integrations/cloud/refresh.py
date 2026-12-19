"""Collect a protected set of inventory plans into a private, transactional local store."""

import argparse
from contextlib import contextmanager
import fcntl
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import sqlite3
import subprocess
import tempfile
import time

PACKAGES = Path(__file__).resolve().parent / "packages"
HOST = runpy.run_path(str(PACKAGES / "cloud-inventory/collect.py"))
LEDGER = runpy.run_path(str(PACKAGES / "cloud-inventory/ledger.py"))
PROVIDERS = {"software", "cloudflare", "aws", "azure", "gcp", "kubernetes"}
LINK_FIELDS = {
    "cloudflare-asset": ("targets", "parents", "matches", "resource"),
    "cloud-resource": ("scope",),
    "cloud-grant": ("principal", "permission"),
    "software-item": (
        "dependencies",
        "usesModel",
        "usesTool",
        "exposesTool",
        "custom",
        "resource",
    ),
}
decode = HOST["decode"]


def check(ok, reason):
    if not ok:
        raise ValueError(reason)


def encode(value):
    return json.dumps(value, sort_keys=True, allow_nan=False, separators=(",", ":"))


def digest(data):
    return hashlib.sha256(encode(data).encode()).hexdigest()


def adapter(name):
    check(name in PROVIDERS, "unsupported provider")
    return runpy.run_path(str(PACKAGES / ("cloud-" + name) / "collect.py"))


def load_plans(paths):
    plans = {}
    for path in paths:
        plan = decode(path.read_bytes())
        name = plan["provider"]
        check(name not in plans, "duplicate provider")
        HOST["plan"](adapter(name), plan)
        plans[name] = plan
    check(plans, "missing plans")
    return plans


def report(plans, snapshots):
    # No cloud credentials or provider configuration in the reporting process.
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        includes = ["  - {package: cloud-inventory}"]
        for name in ["inventory", *sorted(plans)]:
            package = "cloud-" + name
            shutil.copytree(
                PACKAGES / package,
                root / package,
                ignore=shutil.ignore_patterns("__pycache__"),
            )
            if name == "inventory":
                continue
            includes.append(
                "  - {package: "
                + package
                + ", with: {runtime: cloud-inventory/collect.py}}"
            )
            (root / (name + "-plan.json")).write_text(encode(plans[name]))
            (root / (name + ".json")).write_text(encode(snapshots[name]))
        (root / "seikika.yaml").write_text(
            'apiVersion: seikika.com/v1alpha1\nportal: {name: inventory, owner: group:platform, seikika: "0.1"}\ninclude:\n'
            + "\n".join(includes)
            + "\n"
        )
        result = subprocess.run(
            ["seikika", "report", ".", "-o", "json"],
            cwd=root,
            timeout=120,
            capture_output=True,
            env=dict(
                PATH=os.environ["PATH"],
                HOME=tmp,
                SEIKIKA_STATE_DIR=str(root / "state"),
                LANG="C.UTF-8",
            ),
        )
        check(result.returncode == 0, "report failed")
        return decode(result.stdout)


def references(value, records):
    for target in value if isinstance(value, list) else [value]:
        check(target in records, "unresolved relation")
        yield target


def evaluate(plans, snapshots):
    check(plans and plans.keys() == snapshots.keys(), "provider mismatch")
    records = {}
    for name, plan in plans.items():
        for row in HOST["replay"](adapter(name), plan, snapshots[name], time.time()):
            uid = row["externalId"]
            check(uid not in records, "duplicate identity")
            records[uid] = row
    doc = report(plans, snapshots)
    scores = doc["scores"]
    stamps = LEDGER["reconcile"](doc, time.time())
    check(doc["portal"] == "inventory", "unexpected portal")
    for kind, card in (
        ("cloud-scope", "cloud-coverage"),
        ("cloud-resource", "cloud-resource"),
        ("cloudflare-asset", "cloudflare-observability"),
        ("software-item", "software-graph"),
    ):
        wanted = {k for k, row in records.items() if row["kind"] == kind}
        check(
            wanted == set(scores.get(card, {})) == set(doc["results"].get(card, {})),
            "unreconciled identities",
        )
    check(
        stamps == {k: records[k]["data"]["observed"] for k in stamps}, "time mismatch"
    )
    for uid, row in scores.get("software-graph", {}).items():
        summary = doc["results"]["software-graph"][uid]
        check(
            row["rules"] == {"links": "pass"}
            and not summary.get("failing")
            and row["level"] == summary["level"] == "bronze"
            and row["values"]["links"] == records[uid]["data"]["expected"],
            "software links did not reconcile",
        )
    findings = list(LEDGER["findings"](scores))
    for uid, score in scores.get("cloudflare-observability", {}).items():
        verdict = score["rules"]["worker-telemetry"]
        summary = doc["results"]["cloudflare-observability"][uid]
        check(
            verdict in ("pass", "fail") and len(score["rules"]) == 1,
            "undecided telemetry",
        )
        failed = verdict == "fail"
        check(
            score.get("evidence", {})
            == (
                {"worker-telemetry": [records[uid]["data"]["title"]]} if failed else {}
            ),
            "missing telemetry evidence",
        )
        check(
            summary.get("failing", {}) == ({"worker-telemetry": 1} if failed else {})
            and summary["level"] == score["level"] == ("none" if failed else "bronze"),
            "conflicting telemetry result",
        )
        if failed:
            findings.append(("cloudflare-observability", "worker-telemetry", uid))
    return dict(
        stamps=stamps,
        records=sorted(records),
        links=sorted(
            encode([uid, field, target])
            for uid, row in records.items()
            for field in LINK_FIELDS.get(row["kind"], ())
            for target in references(row["data"][field], records)
        ),
        findings=sorted(encode(f) for f in findings),
        report=doc,
        snapshots=snapshots,
    )


@contextmanager
def store(directory):
    directory.mkdir(mode=0o700, exist_ok=True)
    info = directory.lstat()
    check(
        not directory.is_symlink()
        and directory.is_dir()
        and info.st_uid == os.getuid()
        and not info.st_mode & 0o077,
        "private state directory required",
    )
    for name in ("lock", "inventory.sqlite"):
        check(not (directory / name).is_symlink(), "state symlink refused")
    with (directory / "lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        db = sqlite3.connect(directory / "inventory.sqlite")
        try:
            db.execute("PRAGMA synchronous=FULL")
            db.execute(
                "CREATE TABLE IF NOT EXISTS current(id INTEGER PRIMARY KEY CHECK(id=1), plan TEXT, payload TEXT)"
            )
            db.execute(
                "CREATE TABLE IF NOT EXISTS attempts(id INTEGER PRIMARY KEY, started REAL, status TEXT, delta TEXT)"
            )
            yield db
        finally:
            db.close()


def latest(db):
    row = db.execute("SELECT plan,payload FROM current WHERE id=1").fetchone()
    return (row[0], decode(row[1])) if row else (None, None)


def stats(item):
    return dict(
        resources=len(item["report"]["scores"]["cloud-resource"]),
        findings=len(item["findings"]),
        scopes=len(item["stamps"]),
    )


def health(db, plans):
    key, item = latest(db)
    attempt = db.execute(
        "SELECT status FROM attempts ORDER BY id DESC LIMIT 1"
    ).fetchone()
    check(
        attempt == ("published",) and key == digest(plans) and item,
        "missing or failed refresh",
    )
    LEDGER["reconcile"](item["report"], time.time())
    if "software" in plans:
        for row in item["snapshots"]["software"]["scopes"].values():
            check(
                0 <= time.time() - row["generated"] <= 900, "expired software evidence"
            )
    return dict(status="fresh", **stats(item))


def review_removals(db, plans, path):
    key, prior = latest(db)
    held = db.execute(
        "SELECT status,delta FROM attempts ORDER BY id DESC LIMIT 1"
    ).fetchone()
    check(
        path and held and held[0] == "held" and prior and key == digest(plans),
        "no matching review",
    )
    delta = decode(held[1])
    review = digest([key, prior["stamps"], delta])
    HOST["publish"](path, dict(review=review, **delta))
    return dict(status="held", review=review)


def publish(db, plans, collect=HOST["capture"], approve=None):
    # Commit the intent first. A process crash leaves health closed until recovery.
    with db:
        seq = db.execute(
            "INSERT INTO attempts(started,status) VALUES(?,'running')", (time.time(),)
        ).lastrowid
        db.execute("DELETE FROM attempts WHERE id<=?", (seq - 100,))
    try:
        key, prior = latest(db)
        check(
            key is None or key == digest(plans),
            "use a separate state directory after changing coverage",
        )
        snapshots = {name: collect(adapter(name), plan) for name, plan in plans.items()}
        item = evaluate(plans, snapshots)
        if prior:
            check(
                item["stamps"].keys() == prior["stamps"].keys()
                and all(t > prior["stamps"][k] for k, t in item["stamps"].items()),
                "out-of-order refresh",
            )
        old = prior or dict(records=[], findings=[], links=[])
        lost = sorted(set(old["links"]) - set(item["links"]))
        removed = sorted(set(old["records"]) - set(item["records"]))
        gone = sorted(set(old["findings"]) - set(item["findings"]))
        added = sorted(set(item["findings"]) - set(old["findings"]))
        delta = dict(
            removed=removed,
            removedLinks=lost,
            noLongerObserved=gone,
            added=added,
            newRecords=sorted(set(item["records"]) - set(old["records"])),
            newLinks=sorted(set(item["links"]) - set(old["links"])),
        )
        # Bind confirmation to the exact prior generation and proposed removals.
        review = digest([key, old.get("stamps"), delta])
        held = bool(removed or gone or lost) and approve != review
        status = "held" if held else "published"
        with db:
            if not held:
                db.execute(
                    "INSERT OR REPLACE INTO current VALUES(1,?,?)",
                    (digest(plans), encode(item)),
                )
            db.execute(
                "UPDATE attempts SET status=?,delta=? WHERE id=?",
                (status, encode(delta), seq),
            )
        out = dict(
            status=status,
            attempt=seq,
            newRecords=len(delta["newRecords"]),
            newLinks=len(delta["newLinks"]),
            removed=len(removed),
            removedLinks=len(lost),
            added=len(added),
            noLongerObserved=len(gone),
            **stats(item),
        )
        if held:
            out["review"] = review
        return out
    except Exception:
        with db:
            db.execute("UPDATE attempts SET status='failed' WHERE id=?", (seq,))
        raise


def backup(db, plans, path):
    """Export trusted inputs only. Restore recomputes all scores under current code."""
    result = health(db, plans)
    check(path, "missing backup path")
    package = dict(version=1, plan=digest(plans), snapshots=latest(db)[1]["snapshots"])
    HOST["publish"](path, package)
    return dict(result, checksum=digest(package))


def restore(db, plans, path, checksum):
    check(
        latest(db)[0] is None and not db.execute("SELECT 1 FROM attempts").fetchone(),
        "restore requires empty state",
    )
    check(
        path
        and not path.is_symlink()
        and path.is_file()
        and not path.stat().st_mode & 0o077,
        "private input required",
    )
    data = decode(path.read_bytes())
    check(
        digest(data) == checksum
        and data["version"] == 1
        and data["plan"] == digest(plans),
        "backup mismatch",
    )
    check(data["snapshots"].keys() == plans.keys(), "different providers")
    return publish(db, plans, lambda mod, plan: data["snapshots"][mod["PROVIDER"]])


def metrics(db, plans):
    key, item = latest(db)
    check(key == digest(plans) and item, "missing inventory")
    counts = dict(db.execute("SELECT status,count(*) FROM attempts GROUP BY status"))
    age = int(time.time() - min(item["stamps"].values()))
    try:
        result = health(db, plans)
    except ValueError:
        result = dict(status="unknown")
    return dict(result, attempts=counts, oldestSeconds=age)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "action",
        choices=["run", "health", "export", "review", "metrics", "backup", "restore"],
    )
    parser.add_argument("--state", type=Path, required=True)
    parser.add_argument("--plan", action="append", required=True, type=Path)
    parser.add_argument("--approve-removal")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--from-backup", type=Path)
    parser.add_argument("--checksum")
    args = parser.parse_args()
    os.umask(0o077)
    try:
        plans = load_plans(args.plan)
        with store(args.state) as db:
            if args.action == "run":
                result = publish(db, plans, approve=args.approve_removal)
            elif args.action == "backup":
                result = backup(db, plans, args.out)
            elif args.action == "restore":
                result = restore(db, plans, args.from_backup, args.checksum)
            elif args.action == "metrics":
                result = metrics(db, plans)
            elif args.action == "review":
                result = review_removals(db, plans, args.out)
            else:
                result = health(db, plans)
                if args.action == "export":
                    check(args.out, "specify a new report path")
                    HOST["publish"](args.out, latest(db)[1]["report"])
        print(encode(result))
        return (
            2
            if result["status"] in ("held", "unknown")
            else int(bool(result["findings"]))
        )
    except Exception as e:
        result = dict(status="unknown", error=type(e).__name__)
        if type(e).__name__ == "ReadFailure":
            result.update(provider="cloudflare", code=e.status)
        print(encode(result))
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
