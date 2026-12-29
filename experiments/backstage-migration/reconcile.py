#!/usr/bin/env python3
"""Compare a Backstage catalog with the copy a Seikika portal serves through the Backstage surface.

Both sides answer Backstage's Catalog REST API, so the same read runs against each. Prints JSON:
entity counts by kind, refs on one side only, and every field and relation that differs. Exits 1
when an entity of a mapped kind is missing or extra, or a mapped field or relation differs.
Tokens come from the environment and are never printed.
"""

import argparse
import collections
import json
import os
import re
import sys
import urllib.request

KINDS = ["api", "component", "domain", "group", "resource", "system", "user"]
SPEC = {
    "component": ["type", "lifecycle"],
    "api": ["type", "lifecycle"],
    "resource": ["type"],
    "group": ["type"],
}


def read(base, headers, path):
    request = urllib.request.Request(base.rstrip("/") + path, headers=headers)
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def ref(entity):
    meta = entity["metadata"]
    return f"{entity['kind']}:{meta.get('namespace', 'default')}/{meta['name']}".lower()


def people(entities):
    """Each Backstage user's ref to the ref the surface gives that person: the email, sanitized.

    Seikika keys people by email, and the surface replaces characters Backstage forbids in a name.
    """
    out = {}
    for entity in entities:
        if entity["kind"].lower() != "user":
            continue
        email = ((entity.get("spec") or {}).get("profile") or {}).get("email")
        if email:
            out[ref(entity)] = "user:default/" + re.sub(r"[^a-z0-9_.-]", "-", email.lower())
    return out


def index(entities, who):
    return {who.get(ref(e), ref(e)): e for e in entities}


def relations(entity, who):
    return {(r["type"], who.get(r["targetRef"].lower(), r["targetRef"].lower())) for r in entity.get("relations", [])}


def compare(source, target):
    who = people(source)
    old, new = index(source, who), index(target, {})
    out = {
        "missing": sorted(set(old) - set(new)),
        "extra": sorted(set(new) - set(old)),
        "fields": [],
        "relationsLost": [],
        "relationsAdded": [],
    }
    for key in sorted(set(old) & set(new)):
        a, b = old[key], new[key]
        pairs = [("title", a["metadata"].get("title"), b["metadata"].get("title")),
                 ("description", a["metadata"].get("description"), b["metadata"].get("description")),
                 ("tags", sorted(a["metadata"].get("tags") or []), sorted(b["metadata"].get("tags") or []))]
        for name in SPEC.get(a["kind"].lower(), []):
            pairs.append((name, a["spec"].get(name), b["spec"].get(name)))
        for name, x, y in pairs:
            # The package falls back to the name when an entity has no title.
            if name == "title" and x is None:
                continue
            if x != y:
                out["fields"].append([key, name, x, y])
        x, y = relations(a, who), relations(b, {})
        out["relationsLost"] += [[key, *r] for r in sorted(x - y)]
        out["relationsAdded"] += [[key, *r] for r in sorted(y - x)]
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--backstage", required=True, help="Backstage backend base URL")
    parser.add_argument("--portal", required=True, help="Seikika portal base URL")
    parser.add_argument("--as-user", help="dev portals only: the identity to read as")
    parser.add_argument("--surface", default="backstage", help="the surface's name in the manifest")
    args = parser.parse_args()
    source_headers = {"Authorization": "Bearer " + os.environ["SEIKIKA_CATALOG_TOKEN"]}
    portal_headers = {}
    if args.as_user:
        portal_headers["x-seikika-user"] = args.as_user
    else:
        portal_headers["Authorization"] = "Bearer " + os.environ["SEIKIKA_TOKEN"]
    everything = read(args.backstage, source_headers, "/api/catalog/entities")
    source = [e for e in everything if e["kind"].lower() in KINDS]
    target = read(args.portal, portal_headers, f"/x/{args.surface}/api/catalog/entities")
    count = lambda entities: dict(sorted(collections.Counter(e["kind"] for e in entities).items()))
    result = compare(source, target)
    summary = {
        "source": count(everything),
        "notRead": count([e for e in everything if e["kind"].lower() not in KINDS]),
        "portal": count(target),
        **{k + "Count": len(v) for k, v in result.items()},
        **result,
    }
    print(json.dumps(summary, indent=2))
    return 1 if result["missing"] or result["extra"] or result["fields"] or result["relationsLost"] else 0


if __name__ == "__main__":
    sys.exit(main())
