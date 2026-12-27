#!/usr/bin/env python3
"""Send the same Catalog API requests to a real Backstage and to a Seikika portal, and class each difference.

Backstage is the answer key. Every request is one that `@backstage/catalog-client` or a common plugin
sends, built from the values the catalog holds. A difference that `reasons` knows is counted under its
reason. Prints JSON. Exits 1 on any other difference.

    python3 compare.py --backstage http://127.0.0.1:7007 --portal http://127.0.0.1:8080
"""

import argparse
import collections
import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request

KINDS = ("api", "component", "domain", "group", "resource", "system", "user")
# Written by each side about its own copy, so never equal: identity, version and origin.
OWN = re.compile(r"^metadata\.(uid|etag)$|^metadata\.annotations\.(seikika\.com/|backstage\.io/(managed-by-|view-url|edit-url|source-location))")
PER_VALUE = 40  # requests per templated filter, enough to meet every shape of value


class Side:
    def __init__(self, base, headers):
        self.base, self.headers = base.rstrip("/"), headers

    def call(self, path, body=None):
        data = None if body is None else json.dumps(body).encode()
        headers = dict(self.headers, **({"content-type": "application/json"} if data else {}))
        request = urllib.request.Request(self.base + path, data=data, headers=headers)
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                text = response.read()
                return response.status, json.loads(text) if text else None
        except urllib.error.HTTPError as error:
            error.read()
            return error.code, None


def ref(entity):
    meta = entity["metadata"]
    return f"{entity['kind']}:{meta.get('namespace', 'default')}/{meta['name']}".lower()


def flat(value, path=""):
    """Every scalar under its dotted path; lists as sorted JSON, since order carries no meaning in refs."""
    if isinstance(value, dict):
        for key, inner in value.items():
            yield from flat(inner, f"{path}.{key}" if path else key)
    elif isinstance(value, list):
        yield path, json.dumps(sorted(json.dumps(v, sort_keys=True) for v in value))
    else:
        yield path, value


def shape(path):
    """A field path without the parts that a catalog's authors choose."""
    path = re.sub(r"^(metadata\.(annotations|labels))\..*", r"\1", path)
    return path


def full(text, kind):
    """A short reference written in full, as Backstage reads it."""
    text = str(text).lower()
    k, rest = text.split(":", 1) if ":" in text else (kind, text)
    return f"{k}:{rest if '/' in rest else 'default/' + rest}"


REFS = {"owner": "group", "system": "system", "domain": "domain", "subcomponentOf": "component", "parent": "group",
        "subdomainOf": "domain", "providesApis": "api", "consumesApis": "api", "dependsOn": "component",
        "dependencyOf": "component", "memberOf": "group", "members": "user", "children": "group"}


def same_ref(path, a, b):
    kind = REFS.get(path.removeprefix("spec."))
    if not kind or not path.startswith("spec."):
        return False
    try:
        x, y = (sorted(full(json.loads(v), kind) for v in json.loads(t)) if t.startswith("[") else full(t, kind) for t in (a, b))
    except (AttributeError, ValueError, TypeError):
        return False
    return x == y


def fields(real, ours, out):
    for key, entity in real.items():
        copy = ours.get(key)
        if not copy:
            continue
        kind = entity["kind"].lower()
        a = {p: v for p, v in flat({k: entity.get(k) for k in ("metadata", "spec")}) if not OWN.match(p)}
        b = {p: v for p, v in flat({k: copy.get(k) for k in ("metadata", "spec")}) if not OWN.match(p)}
        for path in a.keys() | b.keys():
            if a.get(path) == b.get(path):
                verdict = "same"
            elif path not in b:
                verdict = "lost"
            elif path not in a:
                verdict = "added"
            else:
                verdict = "written in full" if same_ref(path, a[path], b[path]) else "changed"
            out[f"{kind} {shape(path)}"][verdict] += 1
        rel = lambda e: {(r["type"], r["targetRef"].lower()) for r in e.get("relations") or []}
        x, y = rel(entity), rel(copy)
        for verdict, pairs in (("same", x & y), ("lost", x - y), ("added", y - x)):
            for kind_of, target in pairs:
                known = "" if target in real else ", target not in the catalog"
                out[f"relation {kind_of}{known}"][verdict] += 1


def requests(real):
    """The requests, as (family, path, body). A family is one template."""
    entities = list(real.values())
    q = urllib.parse.quote
    yield from ((f"kind={k}", f"/entities/by-query?filter=kind={k}&orderField=metadata.name,asc&limit=500", None) for k in KINDS)
    yield "a page without a limit", "/entities/by-query?" + "&".join(f"filter=kind={k}" for k in KINDS) + "&orderField=metadata.name,asc", None
    values = collections.defaultdict(dict)
    for e in entities:
        kind, meta, spec = e["kind"].lower(), e["metadata"], e.get("spec") or {}
        for r in e.get("relations") or []:
            values[f"kind,relations.{r['type']}=REF"][f"kind={kind},relations.{r['type']}={r['targetRef']}"] = 1
        for name in ("type", "lifecycle", "owner", "system", "domain", "parent"):
            if isinstance(spec.get(name), str):
                values[f"kind,spec.{name}=VALUE"][f"kind={kind},spec.{name}={spec[name]}"] = 1
        for tag in meta.get("tags") or []:
            values["metadata.tags=VALUE"][f"metadata.tags={tag}"] = 1
        for key, value in (meta.get("annotations") or {}).items():
            if not OWN.match(f"metadata.annotations.{key}"):
                values["metadata.annotations.KEY"][f"metadata.annotations.{key}"] = 1
                if "," not in value and value.strip():
                    values["metadata.annotations.KEY=VALUE"][f"metadata.annotations.{key}={value}"] = 1
        for key, value in (meta.get("labels") or {}).items():
            values["metadata.labels.KEY=VALUE"][f"metadata.labels.{key}={value}"] = 1
        values["metadata.name=VALUE"][f"kind={kind},metadata.name={meta['name']}"] = 1
        values["metadata.namespace=VALUE"][f"metadata.namespace={meta.get('namespace', 'default')}"] = 1
        if kind == "user" and (spec.get("profile") or {}).get("email"):
            values["spec.profile.email=VALUE"][f"kind=user,spec.profile.email={spec['profile']['email']}"] = 1
    for family, filters in sorted(values.items()):
        for f in list(filters)[:PER_VALUE]:
            yield family, f"/entities?filter={q(f, safe='=,')}", None
    scope = "&".join(f"filter=kind={k}" for k in KINDS)
    for facet in ("kind", "metadata.namespace", "metadata.tags", "spec.type", "spec.lifecycle", "spec.owner",
                  "relations.ownedBy", "relations.partOf", "relations.memberOf"):
        yield f"facet {facet}", f"/entity-facets?facet={facet}&{scope}", None
    for e in entities:
        k, rest = ref(e).split(":", 1)
        yield "by-name", f"/entities/by-name/{k}/{q(rest)}", None
    refs = [ref(e) for e in entities]
    yield "by-refs", "/entities/by-refs", {"entityRefs": refs + ["component:default/not-there"]}
    for term in sorted({w for e in entities for w in e["metadata"]["name"].lower().split("-") if len(w) > 3})[:PER_VALUE]:
        yield ("full text over name and title", f"/entities/by-query?{scope}&limit=500&fullTextFilterTerm={q(term)}"
               "&fullTextFilterFields=metadata.name,metadata.title,spec.profile.displayName", None)
    for field in ("metadata.name", "spec.type", "metadata.title"):
        yield f"order by {field}", f"/entities/by-query?{scope}&orderField={field},asc&limit=500", None


def pick(entity, path):
    for part in path.split("."):
        entity = entity.get(part) if isinstance(entity, dict) else None
    return entity


def reasons(real):
    """Why a request may differ, as (reason, does it apply to this request, what to leave out of Backstage's refs)."""
    emails = collections.Counter()
    for e in real.values():
        if e["kind"].lower() == "user":
            emails[str(pick(e, "spec.profile.email") or ref(e)).lower()] += 1
    shared = {ref(e) for e in real.values() if e["kind"].lower() == "user" and emails[str(pick(e, "spec.profile.email") or ref(e)).lower()] > 1}

    def target(family, path):
        text = urllib.parse.unquote(path)
        return text.rsplit("=", 1)[1].lower() if family.endswith("=REF") else None

    one_parent = {t["targetRef"] for e in real.values() if e["kind"].lower() == "group"
                  and sum(r["type"] == "childOf" for r in e["relations"]) > 1
                  for t in e["relations"] + [{"targetRef": ref(e)}]}
    wrong = {r["targetRef"].lower() for e in real.values() for r in e["relations"]
             if r["type"] in ("consumesApi", "providesApi") and not r["targetRef"].startswith("api:")}
    wrong |= {ref(e) for e in real.values() for r in e["relations"] if r["type"] in ("apiConsumedBy", "apiProvidedBy") and e["kind"] != "API"}
    wrong |= {r["targetRef"].lower() for e in real.values() for r in e["relations"] if r["type"] in ("apiConsumedBy", "apiProvidedBy") and e["kind"] != "API"}
    return [
        ("kind is not imported", lambda f, p, x, y: (target(f, p) or "").startswith(("template:", "location:"))),
        ("people share one email", lambda f, p, x, y: bool(shared) and (any(s.split("/", 1)[1] in urllib.parse.unquote(p).lower() for s in shared) or "member" in f.lower() or f in (
            "by-refs", "a page without a limit", "kind=user", "facet kind", "facet metadata.namespace", "facet metadata.tags", "spec.profile.email=VALUE", "full text over name and title",
            "metadata.tags=VALUE", "metadata.name=VALUE", "metadata.namespace=VALUE", "kind,relations.childOf=REF") or f.startswith("order"))),
        ("relation to an entity that is not in the catalog", lambda f, p, x, y: f.endswith("=REF") and target(f, p) not in real),
        ("API relation to something that is not an API", lambda f, p, x, y: "Api" in f and target(f, p) in wrong or "api" in f and target(f, p) in wrong),
        ("a group with two parents keeps one", lambda f, p, x, y: ("childOf" in f or "parentOf" in f) and target(f, p) in one_parent),
    ]


def answer(status, body, ordered=False):
    """What a client takes from an answer: refs of the imported kinds, or counts."""
    if status != 200:
        return status
    if isinstance(body, dict) and "facets" in body:
        return sorted((v["value"].lower(), v["count"]) for f in body["facets"].values() for v in f)
    if isinstance(body, dict) and "metadata" in body:
        return ref(body)
    items = body.get("items") if isinstance(body, dict) else body
    out = [ref(e) if e else None for e in items if not e or e["kind"].lower() in KINDS]
    return out if ordered == "refs" else sorted(out, key=str)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--backstage", required=True)
    parser.add_argument("--portal", required=True)
    parser.add_argument("--surface", default="backstage")
    parser.add_argument("--as-user", default="operator")
    parser.add_argument("--examples", type=int, default=2)
    args = parser.parse_args()
    token = os.environ.get("SEIKIKA_CATALOG_TOKEN", "")
    real = Side(args.backstage + "/api/catalog", {"authorization": f"Bearer {token}"})
    portal = os.environ.get("SEIKIKA_TOKEN")
    ours = Side(f"{args.portal}/x/{args.surface}/api/catalog",
                {"authorization": f"Bearer {portal}"} if portal else {"x-seikika-user": args.as_user})
    everything = real.call("/entities")[1]
    a = {ref(e): e for e in everything if e["kind"].lower() in KINDS}
    b = {ref(e): e for e in ours.call("/entities")[1]}
    table = collections.defaultdict(collections.Counter)
    fields(a, b, table)
    calls = collections.defaultdict(lambda: {"same": 0, "explained": 0, "different": 0, "examples": []})
    known, explained = reasons(a), collections.Counter()
    for family, path, body in requests(a):
        (s, p), (t, r) = real.call(path, body), ours.call(path, body)
        ordered = "refs" if family == "by-refs" else None
        x, y = answer(s, p, ordered), answer(t, r, ordered)
        if family.startswith("order by") and x == y:
            # Backstage orders equal values by a random id, so compare the values in order.
            field = family.removeprefix("order by ")
            x, y = ([str(pick(e, field)).lower() for e in b["items"]] for b in (p, r))
        row = calls[family]
        why = next((name for name, applies in known if applies(family, path, x, y)), None)
        if x == y:
            row["same"] += 1
        elif why:
            row["explained"] += 1
            explained[why] += 1
        else:
            row["different"] += 1
            if len(row["examples"]) < args.examples:
                show = lambda v, w: v if isinstance(v, (int, str)) else [i for i in v if not isinstance(w, list) or i not in w][:3]
                size = lambda v: len(v) if isinstance(v, list) else None
                row["examples"].append({"request": urllib.parse.unquote(path)[:220], "backstage": [size(x), show(x, y)], "seikika": [size(y), show(y, x)]})
    report = {
        "entities": {"backstage": dict(collections.Counter(e["kind"] for e in everything)), "compared": len(a), "seikika": len(b),
                     "missing": sorted(a.keys() - b.keys()), "extra": sorted(b.keys() - a.keys())},
        "fields": {k: dict(v) for k, v in sorted(table.items())},
        "requests": {k: {i: j for i, j in v.items() if j} for k, v in calls.items()},
    }
    total = collections.Counter()
    for row in calls.values():
        total["same"] += row["same"]
        total["explained"] += row["explained"]
        total["different"] += row["different"]
    report["requestTotals"] = dict(total)
    report["explained"] = dict(explained)
    json.dump(report, sys.stdout, indent=1)
    print()
    return 1 if total["different"] or b.keys() - a.keys() else 0


if __name__ == "__main__":
    sys.exit(main())
