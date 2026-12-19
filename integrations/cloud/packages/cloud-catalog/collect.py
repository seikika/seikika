"""Replay explicitly scoped identity projections. No credentials or network access."""

import json
from pathlib import Path
import re

PROVIDER = "catalog"
KINDS = ("items",)
PROFILES = json.loads(Path(__file__).with_name("profiles.json").read_bytes())


def require(ok):
    if not ok:
        raise ValueError("invalid catalog projection")


def fetch(*args, **kwargs):
    raise ValueError("replay only")


def identity(profile, item):
    key = profile["key"]
    require(isinstance(item, dict) and set(item) == {key})
    value = item[key]
    if profile["type"] == "integer":
        require(type(value) is int and value >= 0)
    else:
        require(
            isinstance(value, str) and re.fullmatch(r"[a-zA-Z0-9_{}:.-]{1,256}", value)
        )
        if key == "uuid":
            require(re.fullmatch(r"(?:[a-zA-Z0-9_-]+|\{[a-zA-Z0-9_-]+\})", value))
            return value.strip("{}")
    return str(value)


def pages(source, account, responses):
    """Collapse an ordered page stream only after checking every continuation."""
    require(
        source in PROFILES
        and isinstance(account, str)
        and re.fullmatch(r"[a-zA-Z0-9_-]{1,96}", account)
    )
    items = []
    cursor = None
    seen = set()
    total = None
    for page in responses:
        require(
            isinstance(page, dict)
            and set(page) == {"source", "account", "cursor", "next", "items", "total"}
        )
        require(page["source"] == source and page["account"] == account)
        require(page["cursor"] == cursor and cursor not in seen)
        seen.add(cursor)
        require(type(page["total"]) is int and page["total"] >= 0)
        require(total is None or total == page["total"])
        total = page["total"]
        require(isinstance(page["items"], list))
        items.extend(page["items"])
        require(len(items) <= total)
        cursor = page["next"]
        if cursor is not None:
            require(
                isinstance(cursor, str)
                and cursor.strip()
                and cursor not in seen
                and page["items"]
                and len(items) < total
            )
    require(cursor is None and total == len(items))
    data = dict(source=source, account=account, items=items, total=total)
    counts(data)
    return data


def counts(raw):
    require(set(raw) == {"source", "account", "items", "total"})
    require(raw["source"] in PROFILES and isinstance(raw["items"], list))
    require(
        isinstance(raw["account"], str)
        and re.fullmatch(r"[a-zA-Z0-9_-]{1,96}", raw["account"])
    )
    require(type(raw["total"]) is int and raw["total"] == len(raw["items"]))
    profile = PROFILES[raw["source"]]
    require(len({identity(profile, item) for item in raw["items"]}) == raw["total"])
    return {"items": raw["total"]}


def normalize(scope, raw, owners):
    source = raw["source"]
    require(scope == source + "." + raw["account"])
    profile = PROFILES[source]
    for item in raw["items"]:
        uid = identity(profile, item)
        yield profile["kind"], uid, uid, "unspecified"
