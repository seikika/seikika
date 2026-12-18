"""A tiny v1 writer and reader for the payments example, independent of Seikika."""

import hashlib
import json
import re
import stat
import time
import uuid

HEADER = {
    "format": "seikika.dataset/1",
    "scope": "acme",
    "issuer": "ci",
    "portal": "payments",
    "state": {"scheme": "git", "value": "abc"},
}
RECORDS = "seikika.records/1"
NATIVE = "seikika.native/1"
ASSESSMENTS = "seikika.assessments/1"
PUBLICATIONS = "seikika.publications/1"


def digest(body):
    return hashlib.sha256(body).hexdigest()


def produce(root, *, extensions=None):
    """Write a fresh sample inventory. Deliver the returned pin independently."""
    root.mkdir(mode=0o700)
    records = [
        {
            "type": "record",
            "kind": "service",
            "externalId": "service:" + name,
            "data": {"name": name, "tier": tier},
        }
        for name, tier in [("worker", 2), ("api", 1)]
    ]
    body = b"".join(json.dumps(record).encode() + b"\n" for record in records)
    sha = digest(body)
    (root / (sha + ".ndjson")).write_bytes(body)
    manifest = {
        **HEADER,
        "id": uuid.uuid4().hex,
        "createdAt": int(time.time()),
        "requires": [],
        "extensions": extensions if extensions is not None else {},
        "parts": [{"type": RECORDS, "source": "inventory", "sha256": sha}],
    }
    encoded = json.dumps(manifest, indent=2, ensure_ascii=False).encode()
    (root / "dataset.json").write_bytes(encoded)
    return digest(encoded)


def check(condition):
    if not condition:
        raise ValueError("unsupported or invalid payments dataset")


def unique(pairs):
    result = {}
    for key, value in pairs:
        check(key not in result)
        result[key] = value
    return result


def decode(body):
    return json.loads(body.decode("utf-8"), object_pairs_hook=unique)


def verified(path, pin):
    # This small demonstration handles only private, static fixture directories.
    meta = path.lstat()
    check(stat.S_ISREG(meta.st_mode) and meta.st_nlink == 1 and meta.st_size <= 65536)
    body = path.read_bytes()
    check(digest(body) == pin)
    return body


def read_parts(root, manifest):
    parts = {}
    check(isinstance(manifest["parts"], list) and 1 <= len(manifest["parts"]) <= 6)
    for part in manifest["parts"]:
        check(set(part) == {"type", "source", "sha256"})
        kind, source, sha = part["type"], part["source"], part["sha256"]
        check(isinstance(sha, str) and re.fullmatch("[0-9a-f]{64}", sha))
        check((kind, source) not in parts)
        suffix = ".ndjson" if kind in (RECORDS, NATIVE) else ".json"
        parts[kind, source] = verified(root / (sha + suffix), sha)
    return parts


def check_snapshot(snapshot, parts):
    check(
        set(snapshot) == {"definition", "tree", "fixtures", "skip", "version", "epoch"}
    )
    check(re.fullmatch("[0-9a-f]{64}", snapshot["definition"]))
    check(snapshot["fixtures"] is True and snapshot["tree"] is False)
    check(snapshot["skip"] == [] and snapshot["epoch"] is None)
    check(type(snapshot["version"]) is int and snapshot["version"] >= 0)
    check(
        decode(parts.pop((NATIVE, ".")))
        == {
            "entity": "service:api",
            "field": "team",
            "value": "group:ops",
            "revision": 3,
            "author": None,
            "at": None,
            "reason": None,
        }
    )
    check(
        decode(parts.pop((ASSESSMENTS, ".")))
        == {
            "documents": [],
            "quoteProblems": {},
            "qualifiedAssessors": {},
        }
    )
    check(decode(parts.pop((PUBLICATIONS, "."))) == {"reports": []})
    for source in ("seikika", "seikika-assessments"):
        check(parts.pop((RECORDS, source)) == b"")


def inspect(root, pin, *, full=False):
    """Check the expected example profiles and return the original inventory lines."""
    check(not root.is_symlink())
    manifest = decode(verified(root / "dataset.json", pin))
    required = set(HEADER) | {"id", "createdAt", "extensions", "requires", "parts"}
    check(set(manifest) == required | ({"snapshot"} if full else set()))
    check(all(manifest[name] == expected for name, expected in HEADER.items()))
    check(re.fullmatch("[a-zA-Z0-9][a-zA-Z0-9_.:-]{0,127}", manifest["id"]))
    check(type(manifest["createdAt"]) is int and manifest["createdAt"] > 0)
    check(manifest["requires"] == [] and isinstance(manifest["extensions"], dict))
    parts = read_parts(root, manifest)
    if full:
        check_snapshot(manifest["snapshot"], parts)
    check(set(parts) == {(RECORDS, "inventory")})
    rows = parts[RECORDS, "inventory"].splitlines()
    seen = set()
    for line in rows:
        row = decode(line)
        check(set(row) == {"type", "kind", "externalId", "data"})
        check(row["type"] == "record" and row["kind"] == "service")
        check(row["externalId"] == "service:" + row["data"]["name"])
        check(type(row["data"]["tier"]) is int and row["externalId"] not in seen)
        seen.add(row["externalId"])
    return [line.decode("utf-8") for line in rows]
