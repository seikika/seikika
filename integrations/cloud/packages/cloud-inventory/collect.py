"""Capture or replay a trusted provider module against an independently supplied scope plan."""

import json
import math
import re
import os
import tempfile
import runpy
import subprocess
import sys
import time
from pathlib import Path


def decode(data):
    """Never silently replace a duplicate field in a plan, snapshot or CLI reply."""

    def unique(pairs):
        obj = dict(pairs)
        if len(obj) != len(pairs):
            raise ValueError("duplicate JSON key")
        return obj

    def finite(value):
        number = float(value)
        if not math.isfinite(number):
            raise ValueError("non-finite number")
        return number

    return json.loads(
        data, object_pairs_hook=unique, parse_float=finite, parse_constant=finite
    )


def command(*args):
    return decode(
        subprocess.run(
            args,
            check=True,
            stdout=subprocess.PIPE,
            timeout=180,
            stderr=subprocess.PIPE,
        ).stdout
    )


def plan(module, config):
    if set(config) != {"provider", "scopes"}:
        raise ValueError("expected provider and scopes")
    scopes = config["scopes"]
    if not scopes or module["PROVIDER"] != config["provider"]:
        raise ValueError("missing scopes or wrong provider")
    for name, target in scopes.items():
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,127}", name):
            raise ValueError("invalid scope name")
        if not isinstance(target, dict) or set(target) - {
            "minimum",
            "owners",
            "requiredIds",
            "options",
        }:
            raise ValueError("unexpected scope setting")
        ids = target.get("requiredIds", [])
        if (
            not isinstance(ids, list)
            or not all(isinstance(i, str) and i.strip() for i in ids)
            or len(set(ids)) != len(ids)
        ):
            raise ValueError("expected distinct protected identities")
        owners = target.get("owners", {})
        if not isinstance(owners, dict) or not all(
            isinstance(v, str) and v.strip() for pair in owners.items() for v in pair
        ):
            raise ValueError("invalid ownership map")
        options = target.get("options", {})
        if not isinstance(options, dict) or set(options) - set(
            module.get("OPTIONS", ())
        ):
            raise ValueError("unsupported collection options")
        counts = target["minimum"]
        expected = set(module["KINDS"])
        if "extra_kinds" in module:
            expected.update(module["extra_kinds"](target))
        if set(counts) != expected or any(
            type(n) is not int or n < 0 for n in counts.values()
        ):
            raise ValueError(f"{name}: declare a nonnegative minimum for every kind")
    return scopes


def capture(module, config):
    stamp = time.time()
    return {
        "provider": module["PROVIDER"],
        "observed": stamp,
        "scopes": {
            scope: module["fetch"](command, scope, **target.get("options", {}))
            for scope, target in plan(module, config).items()
        },
    }


def record(kind, uid, **data):
    return {
        "type": "record",
        "kind": kind,
        "externalId": uid,
        "data": dict(id=uid, **data),
    }


def access(provider, scope, assignments, principals=()):
    """Share role references without inferring effective access or merging names."""
    prefix = f"{provider}/{scope}/"
    seen = set()
    for title in principals:
        uid = "principal:" + prefix + title
        if uid in seen or not title:
            raise ValueError("invalid principal")
        seen.add(uid)
        yield record("cloud-principal", uid, title=title, provider=provider)
    for principal, binding, permission, boundary in assignments:
        if not all(
            isinstance(v, str) and v.strip()
            for v in (principal, binding, permission, boundary)
        ):
            raise ValueError("incomplete access assignment")
        subject = "principal:" + prefix + principal
        target = "permission:" + prefix + permission
        for kind, uid, title in (
            ("principal", subject, principal),
            ("permission", target, permission),
        ):
            if uid not in seen:
                yield record("cloud-" + kind, uid, title=title, provider=provider)
                seen.add(uid)
        yield record(
            "cloud-grant",
            "grant:" + prefix + binding + "/" + principal,
            title=binding,
            principal=subject,
            permission=target,
            boundary=boundary,
        )


def replay(module, config, snapshot, now):
    scopes = plan(module, config)
    provider = module["PROVIDER"]
    observed = snapshot["observed"]
    if snapshot["provider"] != provider or set(snapshot["scopes"]) != set(scopes):
        raise ValueError("provider or scope set mismatch")
    if (
        type(observed) not in (float, int)
        or not 0 < observed <= now
        or now - observed > 900
    ):
        raise ValueError("snapshot outside 15 minute freshness window")
    seen = set()
    for scope, target in scopes.items():
        sid = f"cloud-scope:{provider}/{scope}"
        raw = snapshot["scopes"][scope]
        if any(not isinstance(raw[kind], list) for kind in target["minimum"]):
            raise ValueError(f"{scope}: malformed inventory")
        counts = module["counts"](raw, **target.get("options", {}))
        for kind, minimum in target["minimum"].items():
            if counts[kind] < minimum:
                raise ValueError(f"{scope}/{kind}: below protected inventory floor")
        yield record(
            "cloud-scope",
            sid,
            provider=provider,
            title=scope,
            counts=counts,
            expected=sum(
                counts.get(k, 0) for k in module.get("RESOURCES", module["KINDS"][:1])
            ),
            observed=observed,
        )
        required = set(target.get("requiredIds", []))
        owners = target.get("owners", {})
        for row in evidence(module, scope, raw, owners):
            uid = row["externalId"]
            if uid in seen:
                raise ValueError(f"duplicate record {uid}")
            seen.add(uid)
            required.discard(uid)
            yield row
        if required:
            raise ValueError(f"{scope}: missing protected identities")


def evidence(module, scope, raw, owners):
    provider = module["PROVIDER"]
    for row in module["normalize"](scope, raw, owners):
        if isinstance(row, dict):
            yield row
            continue
        category, native, title, region = row
        if not all(isinstance(v, str) and v.strip() for v in row):
            raise ValueError(f"{scope}: missing resource attributes")
        uid = f"cloud-resource:{provider}/{scope}/{category}/{native}"
        yield record(
            "cloud-resource",
            uid,
            provider=provider,
            category=category,
            nativeId=native,
            title=title,
            region=region,
            scope=f"cloud-scope:{provider}/{scope}",
            owner=owners.get(native, ""),
        )
    if "assignments" in module:
        principals = module["principals"](raw) if "principals" in module else ()
        yield from access(
            provider, scope, module["assignments"](scope, raw), principals
        )


def publish(path, data):
    """No partially written snapshot becomes visible, even on disk or encoding failure."""
    path = Path(path)
    with tempfile.NamedTemporaryFile(
        mode="w", dir=path.parent, encoding="utf-8"
    ) as stream:
        json.dump(data, stream, allow_nan=False)
        stream.flush()
        os.fsync(stream.fileno())
        os.link(stream.name, path)


def main():
    live = sys.argv[1:2] == ["--capture"]
    source, config_path, path = sys.argv[2:] if live else sys.argv[1:]
    module = runpy.run_path(source)
    config = decode(Path(config_path).read_bytes())
    if live:
        # Never overwrite an existing snapshot on a failed collection.
        data = capture(module, config)
        list(replay(module, config, data, time.time()))
        publish(path, data)
        return
    batch = list(replay(module, config, decode(Path(path).read_bytes()), time.time()))
    for msg in batch:
        print(json.dumps(msg))


if __name__ == "__main__":
    try:
        main()
    except (
        ValueError,
        TypeError,
        KeyError,
        AttributeError,
        OSError,
        subprocess.SubprocessError,
        OverflowError,
        RecursionError,
    ) as exc:
        # A provider or decoder may include private record contents in its error.
        detail = type(exc).__name__
        sys.exit(f"coverage unknown: {detail}")
