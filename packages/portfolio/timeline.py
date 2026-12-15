"""Append dated policy observations, then replay them under the current clause editions."""
import argparse
from datetime import datetime, timezone
from hashlib import sha256
import json
import os
from pathlib import Path
from tempfile import NamedTemporaryFile

from emit import HERE, LIBRARY, decide, measure


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def projection(doc):
    rows = {}
    for r in doc["projects"]:
        if not r.get("id"):
            continue
        key = str(r["id"])
        if key in rows:
            raise ValueError("Duplicate GitHub project ID")
        members = sorted(m[0].lower() for m in r["clo"] if m[4] is False)
        rows[key] = dict(repo=r["repo"], sha=r["sha"], members=sha256(encode(members)).hexdigest(),
                         facts=measure(r))
    return dict(schema=1, observed=doc["observed"], projects=rows)


def append(folder, doc):
    stamp = doc["observed"]
    if datetime.strptime(stamp, "%Y-%m-%d").date().isoformat() != stamp:
        raise ValueError("Expected an ISO collection date")
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / (stamp+".json")
    facts = projection(doc)
    rows = facts.pop("projects")
    records = b",\n".join(encode(k) + b":" + encode(rows[k]) for k in sorted(rows))
    body = encode(facts)[:-1] + b', "projects": {\n' + records + b'\n}}\n'
    with NamedTemporaryFile(dir=folder) as tmp:
        tmp.write(body)
        tmp.flush()
        try:
            os.link(tmp.name, path)
        except FileExistsError:
            if path.read_bytes() != body:
                raise ValueError("Different snapshot already recorded for this date") from None
    return path


def history(doc, folder):
    today = projection(doc)
    current = today["projects"]
    result = []
    for path in sorted(folder.glob("*.json")):
        snapshot = json.loads(path.read_text())
        if snapshot["schema"] != 1 or path.stem != snapshot["observed"]:
            raise ValueError("Invalid archive entry")
        if path.stem == today["observed"]:
            if snapshot != today:
                raise ValueError("Inconsistent observation for same date")
            continue
        prior = snapshot["projects"]
        matched = set(prior) & current.keys()
        result.append(dict(observed=path.stem, paired=len(matched), added=len(current)-len(matched),
                           removed=len(prior)-len(matched)))
        for row in doc["projects"]:
            key = str(row.get("id"))
            if key not in matched:
                continue
            old = prior[key]
            if any(type(v) is not bool for v in old["facts"].values()):
                raise ValueError("Invalid archived observation")
            values = decide(old["facts"])
            row.setdefault("timeline", []).append(dict(
                date=path.stem, sha=old["sha"], sameMembers=old["members"] == current[key]["members"],
                results={k: values[next(iter(v["require"]))] for k, v in LIBRARY.items()}))
    return result


def sample(folder, roster, days):
    """A lightweight scheduled sample of GitHub policy, with no backdated settings."""
    from practices.collectors.refresh import refresh
    today = datetime.now(timezone.utc).date()
    latest = max(folder.glob("*.json"), default=None)
    if latest and (today - datetime.strptime(latest.stem, "%Y-%m-%d").date()).days < days:
        print("Already sampled within interval")
        return
    try:
        rows = list(refresh(roster["projects"]))
        if datetime.now(timezone.utc).date() != today:
            raise ValueError("Crossed UTC midnight during sampling")
    except Exception as error:
        # Preserve the gap even if a retry succeeds. Never publish CLI output, arguments or credentials.
        failed = folder / "failed"
        failed.mkdir(parents=True, exist_ok=True)
        stamp = datetime.now(timezone.utc).isoformat(timespec="microseconds")
        with (failed / (stamp.replace(":", "-")+".json")).open("x") as receipt:
            json.dump(dict(at=stamp, error=type(error).__name__), receipt)
        raise
    print(append(folder, dict(observed=str(today), projects=rows)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["record", "sample"])
    parser.add_argument("--folder", type=Path, default=HERE / "snapshots")
    parser.add_argument("--input", type=Path, default=HERE / "inputs.json")
    parser.add_argument("--days", type=int, default=7)
    args = parser.parse_args()
    if args.days < 1:
        parser.error("The interval must be positive")
    source = json.loads(args.input.read_text())
    if args.command == "record":
        print(append(args.folder, source))
    else:
        sample(args.folder, source, args.days)
