"""Check owner-declared file families in an inert checkout. Python 3.11+."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys


def fingerprint(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("duplicate JSON key")
    return result


def read(path):
    data = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)
    if not isinstance(data, dict):
        raise ValueError("expected an object")
    return data


def require(condition, message):
    if not condition:
        raise ValueError(message)


def label(value):
    return isinstance(value, str) and value.strip() and value.isprintable()


def members(root, folder, suffix):
    # Check every component before descending. Missing directories still
    # produce records, including when the last member was deleted.
    path = root
    for part in folder.split("/"):
        require(re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9._-]*", part), "invalid family directory")
        path = path / part
        require(not path.is_symlink(), f"linked directory {path}")
        if path.exists():
            require(path.is_dir(), f"expected directory {path}")
    if not path.exists():
        return []
    pending, found = [path], []
    while pending:
        for item in pending.pop().iterdir():
            require(not item.is_symlink(), f"linked member {item}")
            if item.is_dir():
                pending.append(item)
            else:
                require(item.is_file(), f"unsupported member {item}")
                if item.name.endswith(suffix):
                    name = item.relative_to(root).as_posix()
                    require(name.isprintable(), "nonprinting path")
                    found.append(name)
    return sorted(found)


def inspect(root, policy, retirements):
    require(root.is_dir() and not root.is_symlink(), "expected a checkout directory")
    require(set(policy) == {"version", "families"} and policy["version"] == "roster/v1",
            "expected roster/v1 and families")
    families = policy["families"]
    require(isinstance(families, dict) and families, "expected at least one family")
    require(retirements.keys() <= families.keys(), "unknown retired family")
    rows = []
    for name, spec in sorted(families.items()):
        require(re.fullmatch("[a-z][a-z0-9-]*", name), "invalid family name")
        require(isinstance(spec, dict) and set(spec) == {"directory", "suffix", "minimum", "owner", "why"},
                f"{name} needs directory, suffix, minimum, owner and why")
        count = spec["minimum"]
        require(type(count) is int and 0 < count <= 2147483647, f"{name} needs a positive integer minimum")
        require(all(label(spec[k]) for k in ("directory", "suffix", "owner", "why"))
                and "/" not in spec["suffix"] and "\\" not in spec["suffix"], f"{name} invalid field")
        files = members(root, spec["directory"], spec["suffix"])
        revision = fingerprint([policy["version"], name, spec])
        status = "covered" if len(files) >= count else "short"
        reason = ""
        if name in retirements:
            decision = retirements[name]
            require(isinstance(decision, dict) and set(decision) == {"revision", "owner", "reason"}
                    and decision["revision"] == revision and decision["owner"] == spec["owner"]
                    and label(decision["reason"]), f"{name} invalid or stale retirement")
            require(not files, f"{name} retired family has live members")
            status, reason = "retired", decision["reason"]
        data = dict(name=name, **spec, members=files, status=status, reason=reason, revision=revision,
                    coverageHash=fingerprint([revision, files, reason]))
        rows.append(dict(type="record", kind="family", externalId="family:" + name, data=data))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("policy", type=Path)
    parser.add_argument("--retirements", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--records", action="store_true", help="emit NDJSON for a Seikika runner")
    mode.add_argument("--json", action="store_true", help="emit the inventory as JSON")
    args = parser.parse_args()
    rows = inspect(args.root, read(args.policy), read(args.retirements) if args.retirements else {})
    if args.records:
        for record in rows:
            print(json.dumps(record, sort_keys=True))
        return 0
    if args.json:
        print(json.dumps([r["data"] for r in rows], sort_keys=True, indent=2))
    else:
        for record in rows:
            row = record["data"]
            print(f"{row['name']} {row['status']} {len(row['members'])}/{row['minimum']} "
                  f"under {row['directory']} ending in {row['suffix']} ({row['owner']})")
            if row["status"] == "short":
                print(f"  Restore missing members or obtain owner retirement. {row['why']}")
            if row["reason"]:
                print(f"  {row['reason']}")
    return int(any(r["data"]["status"] == "short" for r in rows))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, RecursionError) as error:
        print(f"Roster unavailable: {error}", file=sys.stderr)
        sys.exit(2)
