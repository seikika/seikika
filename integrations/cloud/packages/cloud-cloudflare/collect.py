"""Cloudflare v4 inventory. Only list and detail GETs. Never download scripts."""

import ipaddress
import json
import os
from pathlib import Path
import re
import time
import urllib.error
import urllib.parse
import urllib.request

PROVIDER = "cloudflare"
GROUPS = {
    "identity": ("role",),
    "iam": ("permission-group", "resource-group", "member-policy"),
    "dns": ("record",),
    "workers": ("script", "route"),
    "rules": ("ruleset", "rule"),
    "access": ("application", "policy"),
    "r2": ("bucket",),
}
KINDS = ("account", "zone", "member", *(k for group in GROUPS.values() for k in group))
# Opt in individually. Older plans retain their original coverage contract.
EXTRA = {
    "kv": ("storage/kv/namespaces", "id"),
    "d1": ("d1/database", "uuid"),
    "pages": ("pages/projects", "id"),
    "queue": ("queues", "queue_id"),
    "durable-object": ("workers/durable_objects/namespaces", "id"),
}
RESOURCES = (*KINDS, *EXTRA)
OPTIONS = ("features", "jurisdictions")
JURISDICTIONS = ("default", "eu", "us", "fedramp", "fedramp-high")
ORIGIN = "https://api.cloudflare.com/client/v4/"
LIMIT = 16 * 1024 * 1024


def require(ok, why="invalid Cloudflare evidence"):
    if not ok:
        raise ValueError(why)


def settings(features, jurisdictions):
    for names, allowed in ((features, GROUPS | EXTRA), (jurisdictions, JURISDICTIONS)):
        require(isinstance(names, list) and len(set(names)) == len(names))
        require(all(name in allowed for name in names), "unknown Cloudflare option")
    require(("r2" in features) == bool(jurisdictions), "declare R2 jurisdictions")
    return sorted(features), sorted(jurisdictions)


def extra_kinds(target):
    opts = target.get("options", {})
    features, _ = settings(opts.get("features"), opts.get("jurisdictions", []))
    if not {"identity", "iam"}.intersection(features):
        require(target["minimum"]["member"] == 0)
    for feature, kinds in GROUPS.items():
        if feature not in features:
            require(all(target["minimum"][k] == 0 for k in kinds))
    return tuple(k for k in EXTRA if k in features)


class ReadFailure(ValueError):
    def __init__(self, code):
        self.status = code
        super().__init__(f"Cloudflare read failed ({code})")


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs))
    return result


def request(path, query, jurisdiction=None):
    token = os.environ.get("CLOUDFLARE_API_TOKEN")
    if not token and os.environ.get("CREDENTIALS_DIRECTORY"):
        token = (
            (Path(os.environ["CREDENTIALS_DIRECTORY"]) / "cloudflare.token")
            .read_text()
            .strip()
        )
    require(
        token and token.isascii() and token.isprintable(), "need Cloudflare API token"
    )
    headers = {"Authorization": "Bearer " + token, "Accept": "application/json"}
    if jurisdiction:
        headers["cf-r2-jurisdiction"] = jurisdiction
    url = ORIGIN + path + ("?" + urllib.parse.urlencode(query) if query else "")
    req = urllib.request.Request(url, headers=headers, method="GET")
    for attempt in range(3):
        wait = 2**attempt
        try:
            with urllib.request.build_opener(NoRedirect).open(req, timeout=15) as res:
                body = res.read(LIMIT + 1)
                require(res.status == 200 and len(body) <= LIMIT)
                return json.loads(body, object_pairs_hook=unique)
        except urllib.error.HTTPError as exc:
            with exc:
                status = exc.code
                if status not in (408, 429, 500, 502, 503, 504):
                    raise ReadFailure(status) from None
                delay = exc.headers.get("Retry-After")
                if delay is not None:
                    if not delay.isdigit() or len(delay) > 2 or int(delay) > 30:
                        raise ReadFailure(status) from None
                    wait = max(wait, int(delay))
        except OSError:
            status = "transport"
        if attempt < 2:
            time.sleep(wait)
    raise ReadFailure(status)


class Reader:
    def __init__(self, get=request):
        self.get = get
        self.deadline = time.monotonic() + 720
        self.remaining = 1000

    def read(self, path, query=None, jurisdiction=None):
        self.remaining -= 1
        require(
            self.remaining >= 0 and time.monotonic() < self.deadline,
            "Cloudflare read budget exceeded",
        )
        doc = self.get(path, query or {}, jurisdiction)
        require(
            doc.get("success") is True
            and not doc.get("errors")
            and doc.get("result") is not None,
            "Cloudflare API rejected read",
        )
        return doc

    def pages(self, path, params=None, *, mode="page", jurisdiction=None):
        query = dict(params or {})
        cursor = set()
        total = None
        seen = 0
        for page in range(1, 1001):
            if mode in ("page", "count"):
                query.update(
                    page=page, per_page=10 if path.endswith("/pages/projects") else 50
                )
            doc = self.read(path, dict(query), jurisdiction)
            info = doc.get("result_info", {})
            rows = doc["result"]
            if jurisdiction:
                rows = rows["buckets"]
            require(isinstance(rows, list) and isinstance(info, dict))
            require(all(isinstance(row, dict) for row in rows))
            seen += len(rows)
            require(
                type(info.get("count", len(rows))) is int
                and info.get("count", len(rows)) == len(rows)
            )
            require(
                not doc.get("next")
                and not info.get("next")
                and not info.get("has_more")
                or mode == "cursor"
                and (info.get("cursor") or info.get("cursors", {}).get("after"))
            )
            if mode in ("page", "count"):
                if mode == "count" and "total_pages" not in info:
                    size = info["per_page"]
                    require(type(size) is int and size > 0)
                    info = dict(
                        info, total_pages=(info["total_count"] + size - 1) // size
                    )
                require(type(info["total_count"]) is int)
                require(
                    type(info["page"]) is int
                    and info["page"] == page
                    and type(info["total_pages"]) is int
                )
                if page == 1:
                    total = (info["total_count"], info["total_pages"])
                    require(all(type(n) is int and n >= 0 for n in total))
                require(
                    total == (info["total_count"], info["total_pages"])
                    and seen <= total[0],
                    "Cloudflare listing changed",
                )
                require(page <= max(1, total[1]))
                more = page < total[1]
                require(
                    (more and rows and seen < total[0])
                    or (not more and seen == total[0]),
                    "incomplete Cloudflare page",
                )
            else:
                after = info.get("cursor") or info.get("cursors", {}).get("after")
                more = bool(after)
                require(
                    not more
                    or (
                        mode == "cursor"
                        and isinstance(after, str)
                        and after not in cursor
                        and rows
                    )
                )
                if more:
                    query["cursor"] = after
                    cursor.add(after)
                else:
                    require(
                        info.get("total_count", seen) == seen
                        and info.get("total_pages", 1) <= 1
                    )
            yield from rows
            if not more:
                return
        raise ValueError("Cloudflare pagination limit")


def segment(value):
    require(
        isinstance(value, str)
        and re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.-]{0,254}", value),
        "invalid Cloudflare identifier",
    )
    return value


def key(kind, *ids):
    return "/".join([kind, *(segment(v) for v in ids)])


def hostname(value):
    parsed = urllib.parse.urlsplit(value if "://" in value else "//" + value)
    require(not parsed.username and parsed.hostname)
    name = parsed.hostname.rstrip(".").encode("idna").decode().lower()
    try:
        ipaddress.ip_address(name)
    except ValueError:
        require(
            len(name) <= 253
            and all(
                re.fullmatch(r"[a-z0-9*-]{1,63}", x) and x.count("*") <= 1
                for x in name.split(".")
            )
        )
        return name
    raise ValueError("expected DNS name")


def app_links(app, zones, dns):
    parents = set()
    matches = set()
    if app.get("type") == "self_hosted":
        domains = [app.get("domain"), *(app.get("self_hosted_domains") or [])]
        if app.get("destinations") is not None:
            domains = [
                x["uri"]
                for x in app["destinations"]
                if x.get("type", "public") == "public"
            ]
        for domain in filter(None, domains):
            host = hostname(domain)
            suffix = max(
                (z for z in zones if host == z or host.endswith("." + z)),
                key=len,
                default=None,
            )
            if suffix:
                parents.add(zones[suffix])
            pattern = re.compile(re.escape(host).replace(r"\*", "[^.]*"))
            matches.update(
                uid
                for uid, name in dns.items()
                if "*" not in name and pattern.fullmatch(name)
            )
    return sorted(parents), sorted(matches)


def flag(value):
    require(type(value) is bool)
    return "enabled" if value else "disabled"


def rules(reader, add, prefix, scope, parent, kind):
    available = {}
    for row in reader.pages(prefix + "/rulesets", mode="cursor"):
        rid = segment(row["id"])
        require(rid not in available)
        available[rid] = row["kind"]
    pending = [r for r, v in available.items() if v == kind]
    done = set()
    while pending:
        rid = pending.pop()
        if rid in done:
            continue
        done.add(rid)
        require(rid in available, "missing deployed ruleset")
        rkey = add("ruleset", scope, rid, parents=[parent], state=available[rid])
        if available[rid] == "managed":
            continue
        detail = reader.read(prefix + "/rulesets/" + rid)["result"]
        require(
            detail["id"] == rid
            and detail["kind"] == available[rid]
            and isinstance(detail.get("rules"), list)
        )
        for rule in detail["rules"]:
            enabled = flag(rule["enabled"])
            targets = []
            if rule["action"] == "execute" and enabled == "enabled":
                dest = segment(rule["action_parameters"]["id"])
                pending.append(dest)
                targets = [key("ruleset", scope, dest)]
            add(
                "rule",
                scope,
                rid,
                rule["id"],
                parents=[rkey],
                targets=targets,
                state=enabled + "-" + segment(rule["action"]),
            )


def buckets(reader, add, prefix, jurisdictions, account):
    for j in jurisdictions:
        for row in reader.pages(prefix + "/r2/buckets", mode="cursor", jurisdiction=j):
            name = segment(row["name"])
            require(row.get("jurisdiction", j) == j)
            path = prefix + "/r2/buckets/" + name + "/domains/"
            managed = reader.read(path + "managed", jurisdiction=j)["result"]
            custom = reader.read(path + "custom", jurisdiction=j)["result"]["domains"]
            public = flag(managed["enabled"]) == "enabled"
            links = set()
            for domain in custom:
                if flag(domain["enabled"]) == "enabled":
                    public = True
                    links.add(key("zone", domain["zoneId"]))
            add(
                "bucket",
                j,
                name,
                parents=[account],
                matches=sorted(links),
                state="public" if public else "private",
            )


def identities(reader, add, prefix, account, features):
    if "identity" in features:
        for role in reader.pages(prefix + "/roles"):
            add("role", role["id"], parents=[account])
    if "iam" in features:
        for group in reader.pages(prefix + "/iam/permission_groups"):
            add("permission-group", group["id"], parents=[account])
        for boundary in reader.pages(prefix + "/iam/resource_groups", mode="single"):
            add("resource-group", boundary["id"], parents=[account])
    for member in reader.pages(prefix + "/members"):
        roles = member.get("roles") or [] if "identity" in features else []
        principal = add(
            "member",
            member["id"],
            parents=[account],
            targets=[key("role", r["id"]) for r in roles],
            state=member["status"],
        )
        if "iam" in features:
            for policy in member.get("policies") or []:
                require(
                    policy["access"] in ("allow", "deny")
                    and policy["permission_groups"]
                    and policy["resource_groups"]
                )
                add(
                    "member-policy",
                    member["id"],
                    policy["id"],
                    parents=[principal],
                    state=policy["access"],
                    targets=[
                        key("permission-group", g["id"])
                        for g in policy["permission_groups"]
                    ],
                    matches=[
                        key("resource-group", g["id"])
                        for g in policy["resource_groups"]
                    ],
                )


def collect(reader, scope, features, jurisdictions):
    features, jurisdictions = settings(features, jurisdictions)
    require(re.fullmatch("[a-f0-9]{32}", scope), "invalid Cloudflare account")
    prefix = "accounts/" + scope
    require(reader.read(prefix)["result"]["id"] == scope, "wrong Cloudflare account")
    data = {k: [] for k in KINDS}
    data.update(scope=scope, features=features, jurisdictions=jurisdictions)

    def add(kind, *ids, parents=(), targets=(), matches=(), state="present"):
        uid = key(kind, *ids)
        data[kind].append(
            dict(
                key=uid,
                state=state,
                parents=sorted(parents),
                targets=sorted(targets),
                matches=sorted(matches),
            )
        )
        return uid

    account = add("account", scope)
    for kind in features:
        if kind in EXTRA:
            endpoint, identity = EXTRA[kind]
            data[kind] = []
            mode = "count" if kind in ("durable-object", "d1") else "page"
            for entry in reader.pages(prefix + "/" + endpoint, mode=mode):
                add(kind, entry[identity], parents=[account])
    zones = {}
    dns = {}
    for zone in reader.pages("zones", {"account.id": scope}):
        require(zone["account"]["id"] == scope, "foreign Cloudflare zone")
        zid = segment(zone["id"])
        name = hostname(zone["name"])
        require(name not in zones)
        parent = add("zone", zid, parents=[account], state=zone["status"])
        zones[name] = parent
        base = "zones/" + zid
        if "dns" in features:
            for record in reader.pages(base + "/dns_records"):
                require(record.get("zone_id", zid) == zid)
                uid = add(
                    "record", zid, record["id"], parents=[parent], state=record["type"]
                )
                dns[uid] = record["name"].lower().rstrip(".")
        if "workers" in features:
            for route in reader.pages(base + "/workers/routes", mode="single"):
                linked = (
                    []
                    if route.get("script") is None
                    else [key("script", route["script"])]
                )
                add("route", zid, route["id"], parents=[parent], targets=linked)
        if "rules" in features:
            rules(reader, add, base, zid, parent, "zone")

    if {"identity", "iam"}.intersection(features):
        identities(reader, add, prefix, account, features)
    if "workers" in features:
        for script in reader.pages(prefix + "/workers/scripts", mode="single"):
            status = (script.get("observability") or {}).get("enabled")
            add(
                "script",
                script["id"],
                parents=[account],
                state="unknown" if status is None else flag(status),
            )
    if "rules" in features:
        rules(reader, add, prefix, scope, account, "root")
    if "access" in features:
        for app in reader.pages(prefix + "/access/apps"):
            parents, matches = app_links(app, zones, dns)
            uid = add(
                "application",
                app["id"],
                parents=[account, *parents],
                matches=matches,
                state=app["type"],
            )
            for policy in app.get("policies") or []:
                add(
                    "policy",
                    app["id"],
                    policy["id"],
                    parents=[uid],
                    state=policy["decision"],
                )
    if "r2" in features:
        buckets(reader, add, prefix, jurisdictions, account)
    return data


def fetch(run, scope, features=None, jurisdictions=None):
    return collect(
        Reader(), scope, features, [] if jurisdictions is None else jurisdictions
    )


def counts(raw, features=None, jurisdictions=None):
    selected, regions = settings(
        features, [] if jurisdictions is None else jurisdictions
    )
    require(
        raw["features"] == selected and raw["jurisdictions"] == regions,
        "changed Cloudflare coverage",
    )
    expected = set(KINDS) | (set(EXTRA) & set(selected))
    require(set(raw) == expected | {"features", "jurisdictions", "scope"})
    if not {"identity", "iam"}.intersection(selected):
        require(not raw["member"])
    for feature, kinds in GROUPS.items():
        if feature not in selected:
            require(all(raw[k] == [] for k in kinds))
    require(len(raw["account"]) == 1)
    return {k: len(raw[k]) for k in expected}


def principals(raw):
    return (m["key"] for m in raw["member"])


def assignments(scope, raw):
    active = set()
    for member in raw["member"]:
        if member["state"] == "accepted":
            active.add(member["key"])
            for role in member["targets"]:
                yield member["key"], role, role, scope
    for policy in raw["member-policy"]:
        (subject,) = policy["parents"]
        if subject in active and policy["state"] == "allow":
            for perm in policy["targets"]:
                for boundary in policy["matches"]:
                    yield (
                        subject,
                        "/".join([policy["key"], perm, boundary]),
                        perm,
                        boundary,
                    )


def check_links(row, parts, scope):
    """Validate typed joins on replay, including foreign parents with valid IDs."""
    kind = parts[0]
    parent = row["parents"]
    targets = row["targets"]
    matches = row["matches"]
    width = {
        "member-policy": 3,
        "record": 3,
        "route": 3,
        "policy": 3,
        "ruleset": 3,
        "rule": 4,
        "bucket": 3,
    }
    require(len(parts) == width.get(kind, 2))
    tenant = key("account", scope)
    if kind == "account":
        require(not parent)
    elif kind == "application":
        require(
            tenant in parent
            and all(x == tenant or x.startswith("zone/") for x in parent)
        )
    elif kind == "rule":
        require(parent == [key("ruleset", *parts[1:3])])
    elif kind == "member-policy":
        require(
            parent == [key("member", parts[1])]
            and row["state"] in ("allow", "deny")
            and matches
        )
    elif kind == "policy":
        require(parent == [key("application", parts[1])])
    elif kind in ("record", "route") or (kind == "ruleset" and parts[1] != scope):
        require(parent == [key("zone", parts[1])])
    else:
        require(parent == [tenant])
    if kind == "member":
        require(all(x.startswith("role/") for x in targets))
    elif kind == "member-policy":
        require(targets and all(x.startswith("permission-group/") for x in targets))
    elif kind == "rule" and row["state"] == "enabled-execute":
        require(
            len(targets) == 1 and targets[0].startswith("ruleset/" + parts[1] + "/")
        )
    elif kind == "route":
        require(len(targets) <= 1 and all(x.startswith("script/") for x in targets))
    else:
        require(not targets)
    match_kind = {
        "application": "record",
        "bucket": "zone",
        "member-policy": "resource-group",
    }.get(kind)
    require(all(match_kind and x.startswith(match_kind + "/") for x in matches))


def normalize(scope, raw, owners):
    account = key("account", scope)
    require(raw["scope"] == scope and raw["account"][0]["key"] == account)
    prefix = "cloudflare-asset:" + scope + "/"
    kinds = (*KINDS, *(k for k in EXTRA if k in raw["features"]))
    ids = {row["key"] for kind in kinds for row in raw[kind]}
    require(len(ids) == sum(len(raw[k]) for k in kinds), "duplicate Cloudflare asset")
    for kind in kinds:
        for row in raw[kind]:
            uid = row["key"]
            parts = uid.split("/")
            require(len(parts) >= 2 and key(kind, *parts[1:]) == uid)
            require(set(row) == {"key", "state", "parents", "targets", "matches"})
            require(isinstance(row["state"], str) and row["state"].strip())
            require(bool(row["parents"]) == (kind != "account"))
            if kind == "bucket":
                require(parts[1] in raw["jurisdictions"])
            if kind == "script":
                require(row["state"] in ("enabled", "disabled", "unknown"))
            props = dict(
                id=prefix + uid,
                title=uid,
                category=kind,
                state=row["state"],
                resource=f"cloud-resource:cloudflare/{scope}/{kind}/{uid}",
            )
            for field in ("parents", "targets", "matches"):
                links = row[field]
                require(isinstance(links, list) and len(set(links)) == len(links))
                require(all(x in ids for x in links), "unresolved Cloudflare reference")
                props[field] = [prefix + x for x in links]
            check_links(row, parts, scope)
            yield kind, uid, uid, "global"
            yield dict(
                type="record",
                kind="cloudflare-asset",
                externalId=props["id"],
                data=props,
            )
