"""Deterministic catalog input for the Postgres federation load test."""

import hashlib
import json
from datetime import UTC, datetime

GROUPS = ("region", "team", "tier")
CORE = {"slug": "string", "region": "string", "team": "string", "tier": "string",
        "latency": "number", "enabled": "boolean", "description": "string"}
PROBES_PER_LEAF = 24
SIDE_ROWS_PER_KIND = 8
TOPOLOGY = {"primary": (), "peer": (), "division": ("primary",), "root": ("division", "peer")}
FIELD_TYPES = ("string", "number", "boolean", "string")


def kind_names(extra_kinds):
    return ["Service", "Probe", *(f"Aux{k:03}" for k in range(extra_kinds))]


def extra_field(index):
    return f"field{index:04}"


def manifest(portal, fields, kinds, ports):
    definitions = []
    for kind in kinds:
        record = kind.lower()
        schema = dict(CORE) if kind == "Service" else {"slug": "string", "enabled": "boolean"}
        if kind == "Service":
            schema.update({extra_field(i): FIELD_TYPES[i % len(FIELD_TYPES)] for i in range(fields)})
        definition = {
            "name": kind, "identityFrom": ["connector:load"],
            "fields": {key: {"type": value} for key, value in schema.items()},
            "sources": {"default": ["connector:load"]},
            "map": [{"from": f"load/{record}", "id": f"'{record}:' + record.slug", "set": "record"}],
        }
        if kind == "Service":
            definition["display"] = {
                "facts": [{"field": f, "label": f.capitalize()} for f in (*GROUPS, "latency", "enabled")],
                "groupBy": "region",
            }
        definitions.append(definition)

    doc = {
        "apiVersion": "seikika.com/v1alpha1",
        "portal": {"name": portal, "title": portal.capitalize(), "owner": "group:load", "seikika": "0.8"},
        "connectors": [{"name": "load", "package": "builtin:gitlab", "runtime": "remote",
                        "records": [kind.lower() for kind in kinds]}],
        "kinds": definitions,
        "authz": {
            "model": "model.fga",
            "tuples": [{"static": [{"user": "user:reader", "relation": "viewer", "object": f"portal:{portal}"},
                                   {"user": "user:parent", "relation": "viewer", "object": f"portal:{portal}"}]}]
            + [{"kind": kind, "emit": "[{'user': 'portal:" + portal
                + "', 'relation': 'portal', 'object': entity.id}]"} for kind in kinds],
        },
    }
    if TOPOLOGY[portal]:
        doc["federation"] = {"reportSources": {
            child: {"title": child.capitalize(), "url": f"http://127.0.0.1:{ports[child]}",
                    "token": f"LOAD_{child.upper()}_TOKEN", "audience": "members",
                    "refresh": "2s", "maxStaleness": "1d"}
            for child in TOPOLOGY[portal]
        }}
    return doc


def model(kinds):
    return ("model\n  schema 1.1\n\ntype user\n\ntype portal\n"
            "  relations\n    define viewer: [user]\n"
            + "".join(f"\ntype {kind.lower()}\n  relations\n    define portal: [portal]\n"
                      "    define can_view: viewer from portal\n" for kind in kinds))


def allocation(total):
    peer = total // 4
    return {"primary": total - peer, "peer": peer}


def service_fields(leaf, row, fields, seed):
    slug = f"{leaf}-{row:08}"
    data = {
        "slug": slug, "region": f"region-{row % 4}", "team": f"team-{(row // 4) % 8}",
        "tier": f"tier-{(row // 32) % 3}", "latency": (row * 37 % 7000) / 10,
        "enabled": row % 7 != 0, "description": f"Synthetic catalog service {slug}",
    }
    for f in range(fields):
        if (row + f * 3) % 10 < 2:
            continue
        value = (seed + row * 101 + f * 509) % 100003
        if f % 4 in (0, 3):
            value = hashlib.blake2s(f"{seed}:{slug}:{f}".encode(), digest_size=20).hexdigest()
        elif f % 4 == 2:
            value = value % 7 != 0
        else:
            value /= 10
        data[extra_field(f)] = value
    return data


def records(leaf, previous, target, fields, kinds, seed):
    observed = datetime.now(UTC).isoformat(timespec="seconds")
    if not previous:
        for kind in kinds[1:]:
            count = PROBES_PER_LEAF if kind == "Probe" else SIDE_ROWS_PER_KIND
            for row in range(count):
                data = {"slug": f"{leaf}-{row:08}", "enabled": row % 7 != 0}
                yield record(kind, data, observed)
    for row in range(previous, target):
        yield record("Service", service_fields(leaf, row, fields, seed), observed)


def record(kind, data, observed):
    return {"type": "record", "kind": kind.lower(), "externalId": f"{kind.lower()}:{data['slug']}",
            "data": data, "observed_at": observed}


def batches(messages, max_bytes=1_000_000):
    pending, size = [], 0
    for message in messages:
        line = json.dumps(message, separators=(",", ":")).encode()
        if len(line) + 1 > max_bytes:
            raise ValueError("A single synthetic record exceeds the ingest batch size")
        if pending and size + len(line) + 1 > max_bytes:
            yield len(pending), b"\n".join(pending)
            pending, size = [], 0
        pending.append(line)
        size += len(line) + 1
    if pending:
        yield len(pending), b"\n".join(pending)
