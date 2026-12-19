"""Replay Kubernetes List pages into Seikika. No cluster credentials or network."""

import json
import sys
import time
from collections import defaultdict
from pathlib import Path

KINDS = ("Pod", "Service", "ServiceAccount", "Role", "RoleBinding")


def objects(pages, kind):
    """Require a complete sequence for one cluster-wide List at one resourceVersion."""
    token = ""
    seen = set()
    for page in pages:
        if (
            token in seen
            or page["requestToken"] != token
            or page["kind"] != kind + "List"
        ):
            raise ValueError(f"broken {kind} pagination")
        seen.add(token)
        meta = page["metadata"]
        if meta["resourceVersion"] != pages[0]["metadata"]["resourceVersion"]:
            raise ValueError(f"mixed {kind} revisions")
        token = meta.get("continue", "")
        for obj in page["items"]:
            m = obj["metadata"]
            yield (m["namespace"], m["name"]), obj
    if not seen or token:
        raise ValueError(f"incomplete {kind} list")


def records(snapshot, now):
    cluster = snapshot["cluster"]
    if not cluster or "/" in cluster or not 0 <= now - snapshot["observed"] <= 900:
        raise ValueError("invalid cluster or observation outside 15-minute window")
    inventory = {}
    for kind in KINDS:
        rows = inventory[kind] = {}
        for key, obj in objects(snapshot["lists"][kind], kind):
            if key in rows:
                raise ValueError(f"duplicate {kind} {key}")
            rows[key] = obj
    if not inventory["Pod"]:
        raise ValueError("no pods, cannot establish coverage")

    def ident(kind, key):
        return f"{kind}:{cluster}/{key[0]}/{key[1]}"

    def record(kind, key, **data):
        uid = ident(kind, key)
        return dict(type="record", kind=kind, externalId=uid, data=dict(id=uid, **data))

    by_account = defaultdict(list)
    by_namespace = defaultdict(list)
    for key in inventory["ServiceAccount"]:
        yield record("account", key)
    for key, obj in inventory["Pod"].items():
        ns, _ = key
        m = obj["metadata"]
        labels = m.get("labels", {})
        account = ns, obj["spec"].get("serviceAccountName") or "default"
        if account not in inventory["ServiceAccount"]:
            raise ValueError(f"missing account {account}")
        by_account[account].append(ident("pod", key))
        by_namespace[ns].append((ident("pod", key), labels))
        app = labels.get("app.kubernetes.io/name")
        owner = snapshot["owners"].get(f"{cluster}/{ns}/{app}", "") if app else ""
        yield record(
            "pod", key, account=ident("account", account), owner=owner, uid=m["uid"]
        )

    for key, obj in inventory["Service"].items():
        spec = obj["spec"]
        selector = spec.get("selector") or {}
        if spec.get("type") == "LoadBalancer" and not selector:
            raise ValueError("selectorless load balancer needs EndpointSlice evidence")
        targets = [
            pid
            for pid, labels in by_namespace[key[0]]
            if selector and selector.items() <= labels.items()
        ]
        yield record(
            "service", key, mode=spec.get("type", "ClusterIP"), targets=targets
        )

    for key, obj in inventory["Role"].items():
        yield record("role", key, rules=obj.get("rules") or [])
    for key, obj in inventory["RoleBinding"].items():
        ref = obj["roleRef"]
        role = key[0], ref["name"]
        if ref["kind"] != "Role" or role not in inventory["Role"]:
            raise ValueError(f"unsupported or unresolved role {role}")
        accounts = set()
        for subject in obj.get("subjects") or []:
            acct = subject.get("namespace") or key[0], subject["name"]
            if (
                subject["kind"] != "ServiceAccount"
                or acct not in inventory["ServiceAccount"]
            ):
                raise ValueError(f"unsupported or unresolved subject {acct}")
            accounts.add(acct)
        # Preserve the source edges and project the join onto pods for one-hop CEL.
        yield record(
            "binding",
            key,
            role=ident("role", role),
            rules=inventory["Role"][role].get("rules") or [],
            accounts=sorted(ident("account", a) for a in accounts),
            targets=sorted(pid for a in accounts for pid in by_account[a]),
        )


if __name__ == "__main__":
    try:
        batch = list(
            records(json.loads(Path("snapshot.json").read_text()), time.time())
        )
    except (KeyError, ValueError, TypeError, AttributeError, OSError) as exc:
        sys.exit(f"coverage unknown: {exc}")
    for item in batch:
        print(json.dumps(item))
