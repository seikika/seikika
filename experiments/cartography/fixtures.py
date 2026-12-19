"""Open inventory fixtures and packaging for a clean portal."""

import json
import shutil
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROVIDERS = ("aws", "azure", "gcp", "kubernetes")


def cluster(n=1):
    raw = {
        k: []
        for k in (
            "Pod",
            "Service",
            "ServiceAccount",
            "Role",
            "RoleBinding",
            "ClusterRole",
            "ClusterRoleBinding",
        )
    }

    def add(kind, name, **props):
        m = dict(
            name=name,
            namespace=ns,
            uid=f"{ns}-{kind.lower()}-{name}",
            creationTimestamp="2025-01-01T00:00:00Z",
        )
        raw[kind].append(dict(metadata=m, kind=kind, **props))
        return m

    for i in range(n):
        ns = f"shop-{i}"
        for name in ("worker", "default"):
            add("ServiceAccount", name)
        for name, sa, route in (
            ("api", "worker", "edge"),
            ("job", "worker", "batch"),
            ("orphan", "default", "edge"),
        ):
            meta = add(
                "Pod",
                name,
                spec=dict(
                    serviceAccountName=sa,
                    containers=[dict(name="demo", image="example.invalid/demo:1")],
                ),
                status=dict(phase="Running"),
            )
            meta["labels"] = {"route": route}
        add(
            "Service",
            "gateway",
            spec=dict(
                type="LoadBalancer", selector=dict(route="edge"), ports=[dict(port=80)]
            ),
        )
        rules = [dict(apiGroups=[""], resources=["configmaps"], verbs=["get"])]
        if i % 2:
            rules = [
                dict(apiGroups=[""], resources=["pods"], verbs=["get"]),
                dict(apiGroups=[""], resources=["configmaps"], verbs=["update"]),
            ]
        add("Role", "config", rules=rules)
        add(
            "RoleBinding",
            "grant",
            roleRef=dict(
                kind="Role", name="config", apiGroup="rbac.authorization.k8s.io"
            ),
            subjects=[dict(kind="ServiceAccount", name="worker", namespace=ns)],
        )
    return raw


def inputs(n=1):
    return {
        "kubernetes": (
            "demo",
            cluster(n),
            {
                f"shop-{i}/{pod}": "group:payments"
                for i in range(n)
                for pod in ("api", "job")
            },
        ),
        "aws": (
            "123456789012",
            {"Buckets": [dict(Name="blue", Region="us-east-1")]},
            {"blue": "group:storage"},
        ),
        "gcp": (
            "123",
            {"buckets": [dict(name="blue", projectNumber="123", location="US")]},
            {},
        ),
        "azure": (
            "sub",
            {
                "accounts": [
                    dict(
                        name="blue",
                        id="/subscriptions/sub/resourceGroups/g/providers/Microsoft.Storage/storageAccounts/blue",
                        location="eastus",
                    )
                ]
            },
            {},
        ),
    }


def setup(root, datasets):
    includes = []
    for name in ["inventory", *datasets]:
        pkg = "cloud-" + name
        shutil.copytree(ROOT / "integrations" / "cloud" / "packages" / pkg, root / pkg)
        includes.append(
            f"  - {{package: {pkg}"
            + (
                ", with: {runtime: cloud-inventory/collect.py}"
                if name != "inventory"
                else ""
            )
            + "}"
        )
    (root / "seikika.yaml").write_text(
        'apiVersion: seikika.com/v1alpha1\nportal: {name: inventory, owner: group:platform, seikika: "0.1"}\ninclude:\n'
        + "\n".join(includes)
        + "\n"
    )
    for name, (scope, raw, owners) in datasets.items():
        # Fixtures only. Operational floors must be supplied independently.
        target = dict(owners=owners, minimum={k: len(rows) for k, rows in raw.items()})
        (root / f"{name}-plan.json").write_text(
            json.dumps(dict(provider=name, scopes={scope: target}), indent=2)
        )
        (root / f"{name}.json").write_text(
            json.dumps(
                dict(provider=name, observed=time.time(), scopes={scope: raw}), indent=2
            )
        )


if __name__ == "__main__":
    import sys

    root = Path(sys.argv[1])
    root.mkdir()
    setup(root, inputs(2))
