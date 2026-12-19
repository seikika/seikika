"""Read the sole authorized account twice. Keep private evidence in a temporary directory."""

from collections import Counter
import json
import os
from pathlib import Path
import runpy
import ssl
import tempfile

from fixtures import ROOT

REFRESH = runpy.run_path(str(ROOT / "integrations/cloud/refresh.py"))
CF = REFRESH["adapter"]("cloudflare")
check = REFRESH["check"]


def expected(client, scope):
    # An independent reader. No production projection or ID constructors shared.
    tenant = dict(account_id=scope)
    ids = ["account/" + scope]
    for zone in client.zones.list(account={"id": scope}):
        check(zone.account.id == scope, "wrong tenant")
        ids.append("zone/" + zone.id)
        for route in client.workers.routes.list(zone_id=zone.id):
            ids.append(f"route/{zone.id}/{route.id}")
    ids.extend("role/" + r.id for r in client.accounts.roles.list(**tenant))
    ids.extend(
        "permission-group/" + g.id for g in client.iam.permission_groups.list(**tenant)
    )
    ids.extend(
        "resource-group/" + g.id for g in client.iam.resource_groups.list(**tenant)
    )
    for m in client.accounts.members.list(**tenant):
        ids.append("member/" + m.id)
        ids.extend(f"member-policy/{m.id}/{policy.id}" for policy in m.policies or [])
    ids.extend("script/" + s.id for s in client.workers.scripts.list(**tenant))
    for app in client.zero_trust.access.applications.list(**tenant):
        ids.append("application/" + app.id)
        ids.extend(f"policy/{app.id}/{p.id}" for p in app.policies or [])
    ids.extend("kv/" + ns.id for ns in client.kv.namespaces.list(**tenant))
    ids.extend("d1/" + db.uuid for db in client.d1.database.list(**tenant))
    ids.extend("pages/" + p.id for p in client.pages.projects.list(**tenant))
    ids.extend("queue/" + q.queue_id for q in client.queues.list(**tenant))
    ids.extend(
        "durable-object/" + ns.id
        for ns in client.durable_objects.namespaces.list(**tenant)
    )
    return ids


def compare(scope, ids, result):
    expected = Counter("cloudflare-asset:" + scope + "/" + k for k in ids)
    actual = result["report"]["scores"]["cloudflare-observability"]
    check(
        expected == Counter(actual.keys()) and all(v == 1 for v in expected.values()),
        "inconsistent provider inventory",
    )
    return dict(sorted(Counter(k.split("/", 1)[0] for k in ids).items()))


def worker_records(scope, ids):
    workers = [k.split("/", 1)[1] for k in ids if k.startswith("script/")]
    reader = runpy.run_path(str(ROOT / "integrations/cloud/workers.py"))
    rows = reader["read_workers"](scope, workers)
    return dict(
        targets=len(workers),
        recentDeployments=sum(len(r["data"].get("recent", [])) for r in rows),
        scheduledTriggers=sum(len(r["data"].get("cron", [])) for r in rows),
    )


def exercise(client):
    (account,) = client.accounts.list()
    scope = account.id
    ids = expected(client, scope)
    floors = Counter(k.split("/", 1)[0] for k in ids)
    target = dict(
        minimum={k: floors[k] for k in CF["RESOURCES"]},
        options=dict(features=["access", "identity", "iam", "workers", *CF["EXTRA"]]),
    )
    plans = {"cloudflare": dict(provider="cloudflare", scopes={scope: target})}
    with tempfile.TemporaryDirectory() as tmp:
        with REFRESH["store"](Path(tmp)) as db:
            first = REFRESH["publish"](db, plans)
            check(first["status"] == "published", "initial load")
            result = REFRESH["latest"](db)[1]
            matched = compare(scope, ids, result)
        with REFRESH["store"](Path(tmp)) as db:
            again = REFRESH["publish"](db, plans)
            check(
                again["status"] == "published" and not again["added"],
                "unexpected change",
            )
            item = REFRESH["latest"](db)[1]
            compare(scope, ids, item)
            health = REFRESH["health"](db, plans)
            scores = item["report"]["scores"]
            workers = Counter(
                row["rules"]["worker-telemetry"]
                for uid, row in scores["cloudflare-observability"].items()
                if "/script/" in uid
            )
            return dict(
                matched=matched,
                workerRoutes=floors["route"],
                identityCount=len(ids),
                health=health,
                workers=workers,
                rollout=worker_records(scope, ids),
                refreshes=2,
                excluded=["dns", "r2", "rules"],
            )


if __name__ == "__main__":
    import httpx
    from cloudflare import Cloudflare

    # Explicit endpoint, no redirects, no ambient base URL, system trust store.
    try:
        with Cloudflare(
            api_token=os.environ["CLOUDFLARE_API_TOKEN"],
            base_url="https://api.cloudflare.com/client/v4",
            max_retries=1,
            timeout=20,
            http_client=httpx.Client(
                follow_redirects=False, verify=ssl.create_default_context()
            ),
        ) as client:
            print(json.dumps(exercise(client), indent=2))
    except Exception as exc:
        raise SystemExit(
            f"Cloudflare verification incomplete ({type(exc).__name__})"
        ) from None
