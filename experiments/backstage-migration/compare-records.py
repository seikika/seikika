#!/usr/bin/env python3
"""Compare what two connectors read from one catalog: a running Backstage, and its files.

    compare-records.py API.ndjson FILES.ndjson

Each file is the output of `seikika connector records`. Leaves out what only a running catalog has:
`uid`, `etag` and the annotations Backstage writes about where an entity came from. Exits with
status 1 when anything else differs.
"""

import json
import sys

WRITTEN_BY_BACKSTAGE = (
    "backstage.io/managed-by",
    "backstage.io/source-location",
    "backstage.io/view-url",
    "backstage.io/edit-url",
)


def load(path):
    with open(path, encoding="utf-8") as lines:
        rows = [json.loads(line) for line in lines]
    return {row["externalId"]: row["data"] for row in rows if row["type"] == "record"}


def comparable(data):
    """One record without what depends on who read it, and with its lists of references in order."""
    data = {
        key: value for key, value in data.items() if key not in ("repo", "path", "link")
    }
    metadata = {k: v for k, v in data["metadata"].items() if k not in ("uid", "etag")}
    metadata["annotations"] = {
        key: value
        for key, value in (metadata.get("annotations") or {}).items()
        if not key.startswith(WRITTEN_BY_BACKSTAGE)
    }
    data["metadata"] = metadata
    data["relations"] = sorted(json.dumps(r, sort_keys=True) for r in data["relations"])
    data["spec"] = {
        key: sorted(value, key=str) if isinstance(value, list) else value
        for key, value in data["spec"].items()
    }
    return data


def main():
    api, files = map(load, sys.argv[1:3])
    print(f"{len(api)} records from Backstage, {len(files)} from the files")
    different = 0
    for title, ids in (
        ("only in Backstage", api.keys() - files.keys()),
        ("only in the files", files.keys() - api.keys()),
    ):
        for record in sorted(ids):
            different += 1
            print(f"{title}: {record}")
    for record in sorted(api.keys() & files.keys()):
        left, right = comparable(api[record]), comparable(files[record])
        for key in sorted(left.keys() | right.keys()):
            if left.get(key) != right.get(key):
                different += 1
                print(f"{record}: {key} differs")
    print(f"{different} differences")
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
